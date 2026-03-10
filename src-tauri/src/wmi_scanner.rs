// src/wmi_scanner.rs
use windows::{
    core::{BSTR, HSTRING, HRESULT},
    Win32::System::{
        Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance,
            CoInitializeEx, CoSetProxyBlanket, EOAC_NONE, RPC_C_IMP_LEVEL_IMPERSONATE,
            RPC_C_AUTHN_LEVEL_DEFAULT,
        },
        Variant::{VARIANT, VT_BSTR},
        Wmi::{
            IWbemLocator, IWbemServices, WBEM_FLAG_FORWARD_ONLY,
            WBEM_FLAG_RETURN_IMMEDIATELY, WbemLocator,
        },
    },
};
use serde::{Deserialize, Serialize};
use chrono::{Utc, TimeZone};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct InstalledProgram {
    pub name: String,
    pub version: Option<String>,
    pub publisher: Option<String>,
    pub install_date: Option<String>, // ISO 8601
    pub install_location: Option<String>,
    pub uninstall_string: Option<String>,
    pub install_source: Option<String>,
    pub package_name: Option<String>,   // For modern packages
    pub estimated_size_kb: Option<u64>,
    pub is_msi: bool,
    pub scope: InstallScope,           // User vs Machine
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum InstallScope {
    User,
    Machine,
    Unknown,
}

pub struct WmiScanner {
    services: IWbemServices,
}

impl WmiScanner {
    /// Initialize WMI connection. Requires COM to be initialized on thread.
    pub fn new() -> Result<Self, WmiError> {
        unsafe {
            // COM must be initialized per-thread
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED)
                .map_err(|e| WmiError::ComInit(e.code()));

            let locator: IWbemLocator = CoCreateInstance(
                &WbemLocator,
                None,
                CLSCTX_INPROC_SERVER,
            ).map_err(|e| WmiError::LocatorCreate(e.code()))?;

            // Connect to root\cimv2 namespace
            let namespace = BSTR::from("ROOT\\CIMV2");
            let services = locator
                .ConnectServer(
                    &namespace,
                    None, // User
                    None, // Password
                    None, // Locale
                    0,    // Security flags
                    None, // Authority
                    None, // Context
                )
                .map_err(|e| WmiError::ConnectServer(e.code()))?;

            // Set security blanket for WMI proxy
            let _ = CoSetProxyBlanket(
                &services,
                0xFFFFFFFF, // RPC_C_AUTHN_DEFAULT
                0,          // RPC_C_AUTHZ_NONE
                None,
                RPC_C_AUTHN_LEVEL_DEFAULT,
                RPC_C_IMP_LEVEL_IMPERSONATE,
                None,
                EOAC_NONE,
            ).map_err(|e| WmiError::SecurityBlanket(e.code()));

            Ok(Self { services })
        }
    }

    /// Query Win32_Product - slow but thorough (triggers consistency check)
    pub fn scan_win32_product(&self) -> Result<Vec<InstalledProgram>, WmiError> {
        self.execute_query(
            "SELECT Name, Version, Vendor, InstallDate, InstallLocation, 
                    InstallSource, PackageName, IdentifyingNumber
             FROM Win32_Product
             WHERE Name IS NOT NULL",
            |obj| {
                let name = self.get_property_string(obj, "Name")?;
                let version = self.get_property_string(obj, "Version").ok();
                let publisher = self.get_property_string(obj, "Vendor").ok();
                let install_date = self.parse_wmi_date(
                    self.get_property_string(obj, "InstallDate").ok().as_deref()
                );
                let install_location = self.get_property_string(obj, "InstallLocation").ok();
                let install_source = self.get_property_string(obj, "InstallSource").ok();
                let package_name = self.get_property_string(obj, "PackageName").ok();
                let product_code = self.get_property_string(obj, "IdentifyingNumber").ok();

                Ok(InstalledProgram {
                    name,
                    version,
                    publisher,
                    install_date,
                    install_location,
                    uninstall_string: product_code.as_ref().map(|code| 
                        format!("msiexec /x {}", code)
                    ),
                    install_source,
                    package_name,
                    estimated_size_kb: None, // Win32_Product doesn't expose this reliably
                    is_msi: true,
                    scope: InstallScope::Unknown, // Requires additional logic
                })
            },
        )
    }

    /// Query Win32_InstalledWin32Program - faster, modern Windows only (Win10+)
    pub fn scan_installed_programs(&self) -> Result<Vec<InstalledProgram>, WmiError> {
        self.execute_query(
            "SELECT Name, Version, Publisher, InstallDate, InstallLocation,
                    UninstallString, InstallSource
             FROM Win32_InstalledWin32Program",
            |obj| {
                Ok(InstalledProgram {
                    name: self.get_property_string(obj, "Name")?,
                    version: self.get_property_string(obj, "Version").ok(),
                    publisher: self.get_property_string(obj, "Publisher").ok(),
                    install_date: self.parse_wmi_date(
                        self.get_property_string(obj, "InstallDate").ok().as_deref()
                    ),
                    install_location: self.get_property_string(obj, "InstallLocation").ok(),
                    uninstall_string: self.get_property_string(obj, "UninstallString").ok(),
                    install_source: self.get_property_string(obj, "InstallSource").ok(),
                    package_name: None,
                    estimated_size_kb: None,
                    is_msi: false, // Mixed content
                    scope: InstallScope::Unknown,
                })
            },
        )
    }

    /// Query Win32_InstalledStoreProgram - UWP/Store apps
    pub fn scan_store_programs(&self) -> Result<Vec<InstalledProgram>, WmiError> {
        self.execute_query(
            "SELECT Name, PackageName, InstallLocation, Version
             FROM Win32_InstalledStoreProgram",
            |obj| {
                Ok(InstalledProgram {
                    name: self.get_property_string(obj, "Name")?,
                    version: self.get_property_string(obj, "Version").ok(),
                    publisher: None, // Not exposed directly
                    install_date: None,
                    install_location: self.get_property_string(obj, "InstallLocation").ok(),
                    uninstall_string: self.get_property_string(obj, "PackageName")
                        .ok()
                        .map(|pkg| format!("powershell -Command \"Remove-AppxPackage -Package {}\"", pkg)),
                    install_source: None,
                    package_name: self.get_property_string(obj, "PackageName").ok(),
                    estimated_size_kb: None,
                    is_msi: false,
                    scope: InstallScope::User, // Store apps are per-user
                })
            },
        )
    }

    /// Generic query executor with proper resource cleanup
    fn execute_query<F, T>(
        &self,
        query: &str,
        mut mapper: F,
    ) -> Result<Vec<T>, WmiError>
    where
        F: FnMut(&windows::Win32::System::Wmi::IWbemClassObject) -> Result<T, WmiError>,
    {
        unsafe {
            let query_bstr = BSTR::from(query);
            let enumerator = self
                .services
                .ExecQuery(
                    &BSTR::from("WQL"),
                    &query_bstr,
                    WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
                    None,
                )
                .map_err(|e| WmiError::QueryExec(e.code()))?;

            let mut results = Vec::new();
            
            loop {
                let mut objects = [None; 1];
                let mut returned = 0;
                
                enumerator.Next(
                    0, // Timeout
                    &mut objects,
                    &mut returned,
                ).ok(); // Returns S_FALSE when done

                if returned == 0 {
                    break;
                }

                if let Some(obj) = objects[0].as_ref() {
                    match mapper(obj) {
                        Ok(item) => results.push(item),
                        Err(e) => log::warn!("Failed to map WMI object: {:?}", e),
                    }
                }
            }

            Ok(results)
        }
    }

    /// Safe property extraction with type checking
    fn get_property_string(
        &self,
        obj: &windows::Win32::System::Wmi::IWbemClassObject,
        property: &str,
    ) -> Result<String, WmiError> {
        unsafe {
            let name = HSTRING::from(property);
            let mut variant = VARIANT::default();
            
            let _ = obj.Get(
                &name,
                0,
                &mut variant,
                None,
                None,
            ).map_err(|e| WmiError::PropertyGet(e.code()))?;

            // Handle VT_BSTR
            if variant.Anonymous.Anonymous.vt == VT_BSTR {
                let bstr = std::mem::ManuallyDrop::into_inner(variant.Anonymous.Anonymous.Anonymous.bstrVal.clone());
                if !bstr.is_empty() {
                    let s = bstr.to_string();
                    return Ok(s);
                }
            }

            Err(WmiError::TypeMismatch)
        }
    }

    /// Parse WMI date format (YYYYMMDDHHMMSS.MMMMMM(+/-)OOO)
    fn parse_wmi_date(&self, date_str: Option<&str>) -> Option<String> {
        let date_str = date_str?;
        
        // WMI datetime format: 20231015143000.000000+000
        if date_str.len() < 14 {
            return None;
        }

        let year = date_str[0..4].parse::<i32>().ok()?;
        let month = date_str[4..6].parse::<u32>().ok()?;
        let day = date_str[6..8].parse::<u32>().ok()?;
        let hour = date_str[8..10].parse::<u32>().ok()?;
        let minute = date_str[10..12].parse::<u32>().ok()?;
        let second = date_str[12..14].parse::<u32>().ok()?;

        let datetime = Utc.with_ymd_and_hms(year, month, day, hour, minute, second).single()?;
        Some(datetime.to_rfc3339())
    }
}

#[derive(thiserror::Error, Debug)]
pub enum WmiError {
    #[error("COM initialization failed: {0}")]
    ComInit(HRESULT),
    #[error("WMI locator creation failed: {0}")]
    LocatorCreate(HRESULT),
    #[error("ConnectServer failed: {0}")]
    ConnectServer(HRESULT),
    #[error("Security blanket setting failed: {0}")]
    SecurityBlanket(HRESULT),
    #[error("Query execution failed: {0}")]
    QueryExec(HRESULT),
    #[error("Property retrieval failed: {0}")]
    PropertyGet(HRESULT),
    #[error("Type mismatch in variant")]
    TypeMismatch,
    #[error("Null value encountered")]
    NullValue,
}

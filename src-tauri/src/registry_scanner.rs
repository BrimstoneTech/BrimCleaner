// src/registry_scanner.rs
use windows::{
    core::{PCWSTR, PWSTR, HRESULT},
    Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE,
        KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY,
        RegOpenKeyExW, RegQueryValueExW, RegEnumKeyExW,
        RegCloseKey, REG_SZ, REG_DWORD, REG_EXPAND_SZ, REG_SAM_FLAGS, REG_VALUE_TYPE,
    },
};
use serde::Serialize;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::ptr::null_mut;

#[derive(Debug, Serialize, Clone)]
pub struct RegistryProgram {
    pub name: String,
    pub version: Option<String>,
    pub publisher: Option<String>,
    pub install_date: Option<String>,
    pub install_location: Option<String>,
    pub uninstall_string: Option<String>,
    pub display_icon: Option<String>,
    pub estimated_size_kb: Option<u64>,
    pub registry_key: String,    // Full path for uninstall reference
    pub is_64_bit: bool,
    pub is_orphaned: bool,       // InstallLocation doesn't exist
}

pub struct RegistryScanner;

impl RegistryScanner {
    /// Primary entry point - scans both HKLM and HKCU, both bitness
    pub fn scan_all() -> Vec<RegistryProgram> {
        let mut results = Vec::new();
        let mut seen_keys = std::collections::HashSet::new();

        // Scan order matters: HKLM 64-bit → HKLM 32-bit → HKCU 64-bit → HKCU 32-bit
        // Later entries override earlier if duplicate (user overrides machine)
        
        let scan_targets = [
            (HKEY_LOCAL_MACHINE, KEY_READ | KEY_WOW64_64KEY, "HKLM\\64"),
            (HKEY_LOCAL_MACHINE, KEY_READ | KEY_WOW64_32KEY, "HKLM\\32"),
            (HKEY_CURRENT_USER, KEY_READ | KEY_WOW64_64KEY, "HKCU\\64"),
            (HKEY_CURRENT_USER, KEY_READ | KEY_WOW64_32KEY, "HKCU\\32"),
        ];

        for (root, access, tag) in scan_targets {
            let path = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
            match Self::scan_uninstall_key(root, path, access, tag) {
                Ok(programs) => {
                    for prog in programs {
                        // Deduplicate by registry key path
                        if seen_keys.insert(prog.registry_key.clone()) {
                            results.push(prog);
                        }
                    }
                }
                Err(e) => log::error!("Registry scan failed for {}: {}", tag, e),
            }
        }

        results
    }

    fn scan_uninstall_key(
        root: HKEY,
        subkey: &str,
        access: REG_SAM_FLAGS,
        tag: &str,
    ) -> Result<Vec<RegistryProgram>, RegistryError> {
        unsafe {
            let subkey_wide: Vec<u16> = subkey.encode_utf16().chain(Some(0)).collect();
            let mut hkey = HKEY(0);
            
            RegOpenKeyExW(
                root,
                PCWSTR(subkey_wide.as_ptr()),
                0,
                access,
                &mut hkey,
            ).map_err(|e| RegistryError::OpenKey(e.code()))?;

            let mut programs = Vec::new();
            let mut index = 0;
            let mut name_buf = [0u16; 256];
            let mut name_len = 256;

            // Enumerate subkeys (each is a program entry)
            while RegEnumKeyExW(
                hkey,
                index,
                PWSTR(name_buf.as_mut_ptr()),
                &mut name_len,
                None,
                PWSTR(null_mut()),
                None,
                None,
            ).is_ok() {
                let key_name = OsString::from_wide(&name_buf[..name_len as usize]);
                let full_path = format!(r"{}\{}", subkey, key_name.to_string_lossy());
                
                match Self::read_program_entry(hkey, &key_name, &full_path, tag.contains("64")) {
                    Ok(Some(prog)) => programs.push(prog),
                    Ok(None) => {} // Entry without DisplayName - skip
                    Err(e) => log::warn!("Failed to read {}: {}", full_path, e),
                }

                index += 1;
                name_len = 256;
            }

            RegCloseKey(hkey);
            Ok(programs)
        }
    }

    fn read_program_entry(
        parent: HKEY,
        subkey_name: &OsString,
        full_path: &str,
        is_64_bit: bool,
    ) -> Result<Option<RegistryProgram>, RegistryError> {
        unsafe {
            let name_wide: Vec<u16> = subkey_name.to_string_lossy().encode_utf16().chain(Some(0)).collect();
            let mut hkey = HKEY(0);

            RegOpenKeyExW(
                parent,
                PCWSTR(name_wide.as_ptr()),
                0,
                KEY_READ,
                &mut hkey,
            ).map_err(|e| RegistryError::OpenSubKey(e.code()))?;

            // DisplayName is required - if missing, this isn't a valid program entry
            let display_name = match Self::read_string_value(hkey, "DisplayName") {
                Ok(Some(s)) => s,
                _ => {
                    RegCloseKey(hkey);
                    return Ok(None);
                }
            };

            let version = Self::read_string_value(hkey, "DisplayVersion").ok().flatten();
            let publisher = Self::read_string_value(hkey, "Publisher").ok().flatten();
            let install_date = Self::read_string_value(hkey, "InstallDate").ok().flatten();
            let install_location = Self::read_string_value(hkey, "InstallLocation").ok().flatten();
            let uninstall_string = Self::read_string_value(hkey, "UninstallString").ok().flatten();
            let display_icon = Self::read_string_value(hkey, "DisplayIcon").ok().flatten();
            
            // EstimatedSize is in DWORD, KB units
            let estimated_size_kb = Self::read_dword_value(hkey, "EstimatedSize").ok().flatten();

            RegCloseKey(hkey);

            // Check if install location actually exists (orphan detection)
            let is_orphaned = install_location.as_ref()
                .map(|loc| !std::path::Path::new(loc).exists())
                .unwrap_or(true);

            Ok(Some(RegistryProgram {
                name: display_name,
                version,
                publisher,
                install_date,
                install_location,
                uninstall_string,
                display_icon,
                estimated_size_kb: estimated_size_kb.map(|v| v as u64),
                registry_key: full_path.to_string(),
                is_64_bit,
                is_orphaned,
            }))
        }
    }

    fn read_string_value(hkey: HKEY, value_name: &str) -> Result<Option<String>, RegistryError> {
        unsafe {
            let name_wide: Vec<u16> = value_name.encode_utf16().chain(Some(0)).collect();
            let mut data_type = REG_VALUE_TYPE(0);
            let mut data_buf = [0u16; 1024];
            let mut data_len = 2048; // bytes

            let result = RegQueryValueExW(
                hkey,
                PCWSTR(name_wide.as_ptr()),
                None,
                Some(&mut data_type),
                Some(data_buf.as_mut_ptr() as *mut u8),
                Some(&mut data_len),
            );

            if result.is_err() {
                return Ok(None); // Value doesn't exist
            }

            match data_type {
                REG_SZ | REG_EXPAND_SZ => {
                    let chars = data_len as usize / 2;
                    let slice = &data_buf[..chars.saturating_sub(1)]; // Remove null terminator
                    let s = OsString::from_wide(slice).to_string_lossy().into_owned();
                    
                    // Expand environment variables if needed
                    if data_type == REG_EXPAND_SZ {
                        Ok(Some(Self::expand_environment_strings(&s)?))
                    } else {
                        Ok(Some(s))
                    }
                }
                _ => Err(RegistryError::TypeMismatch),
            }
        }
    }

    fn read_dword_value(hkey: HKEY, value_name: &str) -> Result<Option<u32>, RegistryError> {
        unsafe {
            let name_wide: Vec<u16> = value_name.encode_utf16().chain(Some(0)).collect();
            let mut data_type = REG_VALUE_TYPE(0);
            let mut value = 0u32;
            let mut data_len = 4;

            let result = RegQueryValueExW(
                hkey,
                PCWSTR(name_wide.as_ptr()),
                None,
                Some(&mut data_type),
                Some(&mut value as *mut _ as *mut u8),
                Some(&mut data_len),
            );

            if result.is_err() {
                return Ok(None);
            }

            if data_type == REG_DWORD {
                Ok(Some(value))
            } else {
                Err(RegistryError::TypeMismatch)
            }
        }
    }

    fn expand_environment_strings(input: &str) -> Result<String, RegistryError> {
        use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
        
        unsafe {
            let input_wide: Vec<u16> = input.encode_utf16().chain(Some(0)).collect();
            let mut buf = [0u16; 4096];
            let len = ExpandEnvironmentStringsW(
                PCWSTR(input_wide.as_ptr()),
                Some(&mut buf),
            );

            if len == 0 {
                return Err(RegistryError::ExpandEnv);
            }

            let s = OsString::from_wide(&buf[..(len - 1) as usize]);
            Ok(s.to_string_lossy().into_owned())
        }
    }
}

#[derive(thiserror::Error, Debug)]
pub enum RegistryError {
    #[error("Failed to open registry key: {0}")]
    OpenKey(HRESULT),
    #[error("Failed to open subkey: {0}")]
    OpenSubKey(HRESULT),
    #[error("Type mismatch when reading value")]
    TypeMismatch,
    #[error("Failed to expand environment strings")]
    ExpandEnv,
}

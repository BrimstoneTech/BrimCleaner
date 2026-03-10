// src/software_inventory.rs
use crate::{wmi_scanner::*, registry_scanner::*};
use std::collections::HashMap;
use serde::{Serialize, Deserialize};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SoftwareInventory {
    pub programs: Vec<UnifiedProgram>,
    pub scan_metadata: ScanMetadata,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ScanMetadata {
    pub timestamp: String,
    pub total_detected: usize,
    pub wmi_count: usize,
    pub registry_count: usize,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct UnifiedProgram {
    pub id: String,  // Deterministic hash of name+version+publisher
    pub name: String,
    pub version: Option<String>,
    pub publisher: Option<String>,
    pub sources: Vec<DetectionSource>, // Where we found it
    pub install_paths: Vec<String>,
    pub uninstall_commands: Vec<String>,
    pub size_kb: Option<u64>,
    pub install_date: Option<String>,
    pub confidence: DetectionConfidence,
    pub is_orphaned: bool,
    pub scope: InstallScope,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum DetectionSource {
    WmiWin32Product,
    WmiInstalledProgram,
    WmiStoreProgram,
    RegistryMachine64,
    RegistryMachine32,
    RegistryUser64,
    RegistryUser32,
    PackageManagerWinget, // Future
    PackageManagerChoco,  // Future
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum DetectionConfidence {
    High,    // Multiple sources agree
    Medium,  // Single authoritative source (WMI Product)
    Low,     // Registry only, missing metadata
}

pub struct InventoryBuilder;

impl InventoryBuilder {
    pub fn build() -> SoftwareInventory {
        let wmi_scanner = WmiScanner::new().expect("WMI initialization failed");
        
        // Parallel scanning where possible
        let wmi_products = wmi_scanner.scan_win32_product().unwrap_or_default();
        let wmi_installed = wmi_scanner.scan_installed_programs().unwrap_or_default();
        let wmi_store = wmi_scanner.scan_store_programs().unwrap_or_default();
        let registry = RegistryScanner::scan_all();

        let mut unified: HashMap<String, UnifiedProgram> = HashMap::new();

        // Merge WMI Win32_Product (most authoritative for MSIs)
        for prog in wmi_products {
            let id = Self::generate_id(&prog.name, prog.version.as_deref(), prog.publisher.as_deref());
            
            unified.insert(id.clone(), UnifiedProgram {
                id,
                name: prog.name,
                version: prog.version,
                publisher: prog.publisher,
                sources: vec![DetectionSource::WmiWin32Product],
                install_paths: prog.install_location.into_iter().collect(),
                uninstall_commands: prog.uninstall_string.into_iter().collect(),
                size_kb: prog.estimated_size_kb,
                install_date: prog.install_date,
                confidence: DetectionConfidence::Medium,
                is_orphaned: false,
                scope: prog.scope,
            });
        }

        // Merge WMI InstalledWin32Program (catches non-MSI)
        for prog in wmi_installed {
            let id = Self::generate_id(&prog.name, prog.version.as_deref(), prog.publisher.as_deref());
            
            unified.entry(id.clone())
                .and_modify(|existing| {
                    existing.sources.push(DetectionSource::WmiInstalledProgram);
                    existing.confidence = DetectionConfidence::High;
                    if let Some(ref loc) = prog.install_location {
                        if !existing.install_paths.contains(loc) {
                            existing.install_paths.push(loc.clone());
                        }
                    }
                })
                .or_insert_with(|| UnifiedProgram {
                    id,
                    name: prog.name,
                    version: prog.version,
                    publisher: prog.publisher,
                    sources: vec![DetectionSource::WmiInstalledProgram],
                    install_paths: prog.install_location.into_iter().collect(),
                    uninstall_commands: prog.uninstall_string.into_iter().collect(),
                    size_kb: prog.estimated_size_kb,
                    install_date: prog.install_date,
                    confidence: DetectionConfidence::Medium,
                    is_orphaned: false,
                    scope: prog.scope,
                });
        }

        // Merge WMI Store programs
        for prog in wmi_store {
            let id = Self::generate_id(&prog.name, prog.version.as_deref(), prog.publisher.as_deref());
            unified.entry(id.clone())
                .and_modify(|existing| {
                    existing.sources.push(DetectionSource::WmiStoreProgram);
                    if existing.sources.len() > 1 {
                        existing.confidence = DetectionConfidence::High;
                    }
                })
                .or_insert_with(|| UnifiedProgram {
                    id,
                    name: prog.name,
                    version: prog.version,
                    publisher: prog.publisher,
                    sources: vec![DetectionSource::WmiStoreProgram],
                    install_paths: prog.install_location.into_iter().collect(),
                    uninstall_commands: prog.uninstall_string.into_iter().collect(),
                    size_kb: prog.estimated_size_kb,
                    install_date: prog.install_date,
                    confidence: DetectionConfidence::Medium,
                    is_orphaned: false,
                    scope: prog.scope,
                });
        }

        // Merge Registry (catches everything else, including orphans)
        for prog in registry {
            let id = Self::generate_id(&prog.name, prog.version.as_deref(), prog.publisher.as_deref());
            
            let source = match (prog.registry_key.contains("HKLM"), prog.is_64_bit) {
                (true, true) => DetectionSource::RegistryMachine64,
                (true, false) => DetectionSource::RegistryMachine32,
                (false, true) => DetectionSource::RegistryUser64,
                (false, false) => DetectionSource::RegistryUser32,
            };

            unified.entry(id.clone())
                .and_modify(|existing| {
                    existing.sources.push(source.clone());
                    if existing.sources.len() > 1 {
                        existing.confidence = DetectionConfidence::High;
                    }
                    existing.is_orphaned = prog.is_orphaned;
                })
                .or_insert_with(|| UnifiedProgram {
                    id,
                    name: prog.name,
                    version: prog.version,
                    publisher: prog.publisher,
                    sources: vec![source],
                    install_paths: prog.install_location.into_iter().collect(),
                    uninstall_commands: prog.uninstall_string.into_iter().collect(),
                    size_kb: prog.estimated_size_kb,
                    install_date: prog.install_date,
                    confidence: DetectionConfidence::Low,
                    is_orphaned: prog.is_orphaned,
                    scope: if prog.registry_key.contains("HKCU") { 
                        InstallScope::User 
                    } else { 
                        InstallScope::Machine 
                    },
                });
        }

        let programs: Vec<UnifiedProgram> = unified.into_values().collect();
        SoftwareInventory {
            scan_metadata: ScanMetadata {
                timestamp: chrono::Utc::now().to_rfc3339(),
                total_detected: programs.len(), // Updated from 0
                wmi_count: 0,
                registry_count: 0,
            },
            programs,
        }
    }

    fn generate_id(name: &str, version: Option<&str>, publisher: Option<&str>) -> String {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        
        let mut hasher = DefaultHasher::new();
        name.to_lowercase().hash(&mut hasher);
        version.map(|v| v.to_lowercase()).hash(&mut hasher);
        publisher.map(|p| p.to_lowercase()).hash(&mut hasher);
        
        format!("{:016x}", hasher.finish())
    }
}

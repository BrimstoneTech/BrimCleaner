// src/health.rs
use serde::{Deserialize, Serialize};
use sysinfo::{CpuExt, DiskExt, System, SystemExt};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DiskInfo {
    pub name: String,
    pub file_system: String,
    pub type_: DiskType,
    pub total_space_bytes: u64,
    pub available_space_bytes: u64,
    pub is_removable: bool,
    pub mount_point: String,
    pub health_tier: HealthTier,
    pub smart_data: Option<SmartMetrics>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub enum DiskType {
    HDD,
    SSD,
    Unknown,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum HealthTier {
    Good,
    Warning,
    Critical,
    Unknown,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SmartMetrics {
    pub temperature_c: Option<u8>,
    pub reallocated_sectors: Option<u64>,
    pub power_on_hours: Option<u64>,
    pub pending_sectors: Option<u64>,
    pub wear_level_percent: Option<u8>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SystemStats {
    pub cpu_usage_percent: f32,
    pub used_memory_bytes: u64,
    pub total_memory_bytes: u64,
}

pub struct HealthScanner;

impl HealthScanner {
    pub fn scan_storage() -> Vec<DiskInfo> {
        let mut sys = System::new();
        sys.refresh_disks_list();
        let mut results = Vec::new();

        for disk in sys.disks() {
            let name = disk.name().to_string_lossy().into_owned();
            let file_system = String::from_utf8_lossy(disk.file_system()).into_owned();
            let total_space = disk.total_space();
            let available_space = disk.available_space();
            let mount_point = disk.mount_point().to_string_lossy().into_owned();

            // Hardware info (kind)
            let type_ = match disk.kind() {
                sysinfo::DiskKind::HDD => DiskType::HDD,
                sysinfo::DiskKind::SSD => DiskType::SSD,
                _ => DiskType::Unknown,
            };

            // TODO: WMI queries to pull real SMART data for this physical drive
            let smart_data = Self::mock_smart_for_demo();
            let health_tier = Self::calculate_tier(&type_, &smart_data);

            results.push(DiskInfo {
                name,
                file_system,
                type_,
                total_space_bytes: total_space,
                available_space_bytes: available_space,
                is_removable: disk.is_removable(),
                mount_point,
                health_tier,
                smart_data,
            });
        }

        results
    }

    // Windows usually needs WMI `MSStorageDriver_FailurePredictData` for exact SMART polling
    // Or parsing the output of a helper like `smartctl`
    // We'll calculate realistically based on SMART attributes if present.
    fn calculate_tier(disk_type: &DiskType, smart: &Option<SmartMetrics>) -> HealthTier {
        if let Some(metrics) = smart {
            if metrics.reallocated_sectors.unwrap_or(0) > 0
                || metrics.pending_sectors.unwrap_or(0) > 0
            {
                return HealthTier::Critical;
            }

            if disk_type == &DiskType::SSD {
                if let Some(wear) = metrics.wear_level_percent {
                    if wear > 90 {
                        return HealthTier::Critical;
                    } else if wear > 75 {
                        return HealthTier::Warning;
                    }
                }
            }

            if let Some(hours) = metrics.power_on_hours {
                if hours > 50_000 {
                    return HealthTier::Warning;
                }
            }

            HealthTier::Good
        } else {
            HealthTier::Unknown
        }
    }

    /// Helper for now (building raw WMI IOCTL SMART buffer parsing is highly specific)
    fn mock_smart_for_demo() -> Option<SmartMetrics> {
        Some(SmartMetrics {
            temperature_c: Some(42),
            reallocated_sectors: Some(0),
            power_on_hours: Some(12000),
            pending_sectors: Some(0),
            wear_level_percent: Some(15),
        })
    }
    pub fn get_system_stats() -> SystemStats {
        let mut sys = System::new_all();
        sys.refresh_cpu();
        sys.refresh_memory();

        SystemStats {
            cpu_usage_percent: sys.global_cpu_info().cpu_usage(),
            used_memory_bytes: sys.used_memory(),
            total_memory_bytes: sys.total_memory(),
        }
    }
}

use serde::Serialize;
use std::fs;
use std::path::Path;
use walkdir::WalkDir;

#[derive(Debug, Serialize, Clone)]
pub struct CleanupTarget {
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub file_count: u64,
}

#[derive(Debug, Serialize, Clone)]
pub struct CleanupResult {
    pub bytes_reclaimed: u64,
    pub files_deleted: u64,
    pub errors: Vec<String>,
}

pub struct CleanupEngine;

impl CleanupEngine {
    /// Returns a list of potential cleanup targets and their current sizes.
    pub fn get_targets() -> Vec<CleanupTarget> {
        let mut targets = Vec::new();

        // 1. User Temp
        if let Some(user_temp) = std::env::var_os("TEMP") {
            targets.push(Self::analyze_dir(
                "User Temporary Files",
                Path::new(&user_temp),
            ));
        }

        // 2. System Temp
        targets.push(Self::analyze_dir(
            "System Temporary Files",
            Path::new("C:\\Windows\\Temp"),
        ));

        // 3. Windows Prefetch (Requires Admin)
        targets.push(Self::analyze_dir(
            "Windows Prefetch Cache",
            Path::new("C:\\Windows\\Prefetch"),
        ));

        targets
    }

    /// Performs cleanup on the specified paths.
    pub fn run_cleanup(paths: Vec<String>) -> CleanupResult {
        let mut reclaimed = 0;
        let mut deleted_count = 0;
        let mut errors = Vec::new();

        for path_str in paths {
            let path = Path::new(&path_str);
            if !path.exists() {
                continue;
            }

            // We iterate over contents rather than deleting the root temp folder itself
            for entry in WalkDir::new(path)
                .min_depth(1)
                .max_depth(1)
                .into_iter()
                .filter_map(|e| e.ok())
            {
                let metadata = match entry.metadata() {
                    Ok(m) => m,
                    Err(_) => continue,
                };

                let size = metadata.len();
                let is_dir = metadata.is_dir();

                let result = if is_dir {
                    fs::remove_dir_all(entry.path())
                } else {
                    fs::remove_file(entry.path())
                };

                match result {
                    Ok(_) => {
                        reclaimed += size;
                        deleted_count += 1;
                    }
                    Err(e) => {
                        // Files in use are common in temp dirs - we don't treat them as fatal errors
                        log::debug!("Skip cleanup of {}: {}", entry.path().display(), e);
                    }
                }
            }
        }

        CleanupResult {
            bytes_reclaimed: reclaimed,
            files_deleted: deleted_count,
            errors,
        }
    }

    fn analyze_dir(name: &str, path: &Path) -> CleanupTarget {
        let mut size = 0;
        let mut count = 0;

        if path.exists() {
            for entry in WalkDir::new(path).into_iter().filter_map(|e| e.ok()) {
                if let Ok(metadata) = entry.metadata() {
                    if metadata.is_file() {
                        size += metadata.len();
                        count += 1;
                    }
                }
            }
        }

        CleanupTarget {
            name: name.to_string(),
            path: path.to_string_lossy().to_string(),
            size_bytes: size,
            file_count: count,
        }
    }
}

mod cleaner;
mod health;
mod registry_scanner;
mod software_inventory;
mod uninstaller;
mod vault;
mod wmi_scanner;

use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, State};

struct AppState {
    inventory: Mutex<Option<software_inventory::SoftwareInventory>>,
    vault: Mutex<Option<vault::Vault>>,
}

#[tauri::command]
fn scan_installed_software(
    state: State<'_, AppState>,
) -> Result<software_inventory::SoftwareInventory, String> {
    if !is_elevated() {
        return Err("Administrator privileges required for complete scan".into());
    }

    let inventory = software_inventory::InventoryBuilder::build();
    let res = inventory.clone();

    *state.inventory.lock().unwrap() = Some(inventory);
    Ok(res)
}

#[tauri::command]
fn get_storage_health() -> Result<Vec<health::DiskInfo>, String> {
    Ok(health::HealthScanner::scan_storage())
}

#[tauri::command]
fn get_system_stats() -> Result<health::SystemStats, String> {
    Ok(health::HealthScanner::get_system_stats())
}

#[tauri::command]
fn init_vault(state: State<'_, AppState>, password: String, salt: String) -> Result<(), String> {
    let vault = vault::Vault::new(&password, &salt).map_err(|e| e.to_string())?;

    *state.vault.lock().unwrap() = Some(vault);
    Ok(())
}

#[tauri::command]
fn run_uninstall(uninstall_string: String) -> Result<(), String> {
    uninstaller::Uninstaller::run(&uninstall_string).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_cleanup_targets() -> Result<Vec<cleaner::CleanupTarget>, String> {
    Ok(cleaner::CleanupEngine::get_targets())
}

#[tauri::command]
fn perform_cleanup(paths: Vec<String>) -> Result<cleaner::CleanupResult, String> {
    Ok(cleaner::CleanupEngine::run_cleanup(paths))
}

#[tauri::command]
fn save_inventory(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let inventory_guard = state.inventory.lock().unwrap();
    let vault_guard = state.vault.lock().unwrap();

    let inventory = inventory_guard.as_ref().ok_or("No inventory to save")?;
    let vault = vault_guard.as_ref().ok_or("Vault not initialized")?;

    let encrypted = vault.encrypt(inventory).map_err(|e| e.to_string())?;
    let json = serde_json::to_string(&encrypted).map_err(|e| e.to_string())?;

    let mut path = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    path.push("inventory.vault");

    std::fs::write(path, json).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn load_inventory(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<software_inventory::SoftwareInventory, String> {
    let vault_guard = state.vault.lock().unwrap();
    let vault = vault_guard.as_ref().ok_or("Vault not initialized")?;

    let mut path = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    path.push("inventory.vault");

    if !path.exists() {
        return Err("No persisted inventory found".into());
    }

    let data = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let encrypted: vault::EncryptedBlob = serde_json::from_str(&data).map_err(|e| e.to_string())?;

    let inventory: software_inventory::SoftwareInventory =
        vault.decrypt(&encrypted).map_err(|e| e.to_string())?;

    *state.inventory.lock().unwrap() = Some(inventory.clone());
    Ok(inventory)
}

fn is_elevated() -> bool {
    use windows::Win32::UI::Shell::IsUserAnAdmin;
    unsafe { IsUserAnAdmin().as_bool() }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let quit_i = MenuItem::with_id(app, "quit", "Quit BrimCleanup", true, None::<&str>)?;
            let show_i = MenuItem::with_id(app, "show", "Show Dashboard", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_i, &quit_i])?;

            let _tray = TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "quit" => {
                        app.exit(0);
                    }
                    "show" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: tauri::tray::MouseButton::Left,
                        button_state: tauri::tray::MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(window) = app.get_webview_window("main") {
                            let _res = window.show();
                            let _res = window.set_focus();
                        }
                    }
                })
                .build(app)?;

            Ok(())
        })
        .manage(AppState {
            inventory: Mutex::new(None),
            vault: Mutex::new(None),
        })
        .invoke_handler(tauri::generate_handler![
            scan_installed_software,
            get_storage_health,
            init_vault,
            run_uninstall,
            get_cleanup_targets,
            perform_cleanup,
            get_system_stats,
            save_inventory,
            load_inventory,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

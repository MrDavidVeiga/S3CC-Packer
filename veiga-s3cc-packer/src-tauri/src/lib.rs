mod cc_links;
mod commands;
mod library;
mod game_paths;
mod merge_manifest;
mod system_appearance;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            system_appearance::get_system_appearance,
            commands::detect_sims3_sources,
            commands::verify_ccs,
            commands::cancel_operation,
            commands::export_ccs,
            commands::zip_ccs,
            commands::get_package_preview,
            library::scan_library,
            library::scan_save_games,
            library::validate_standard_input,
            cc_links::match_cc_catalog,
            cc_links::save_cc_catalog,
            cc_links::export_cc_links
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

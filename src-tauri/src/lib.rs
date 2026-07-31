pub mod commands;
pub mod file_ops;
pub mod models;
pub mod sidecar;
pub mod validation;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        .invoke_handler(tauri::generate_handler![
            commands::select_pdf_file,
            commands::start_conversion,
            commands::validate_page_range,
            commands::validate_output_folder
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

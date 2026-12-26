pub mod commands;
pub mod domain;
pub mod services;
pub mod storage;

use storage::db::Database;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let app_data = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("Could not resolve app data directory: {e}"))?;
            let db_path = app_data.join("studio.db");
            let db = Database::open(&db_path)?;
            app.manage(db);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::update_settings,
            commands::add_junk_pattern,
            commands::list_style_profiles,
            commands::save_style_profile,
            commands::delete_style_profile,
            commands::add_style_sample,
            commands::delete_style_sample,
            commands::list_books,
            commands::save_book,
            commands::delete_book,
            commands::list_chapters,
            commands::get_chapter,
            commands::update_chapter,
            commands::reclean_chapter_source,
            commands::delete_chapter,
            commands::import_chapter_url,
            commands::scan_book_toc_cmd,
            commands::import_chapter_text,
            commands::import_book_epub,
            commands::list_glossary,
            commands::save_glossary_term,
            commands::delete_glossary_term,
            commands::build_chapter_prompt,
            commands::get_ai_config,
            commands::update_ai_config,
            commands::list_ai_cli_providers,
            commands::list_ai_models,
            commands::check_ai_cli_provider,
            commands::run_chapter_translation,
            commands::run_chapter_qa_fix,
            commands::extract_chapter_glossary,
            commands::prescan_book_glossary,
            commands::approve_glossary_term,
            commands::approve_all_glossary,
            commands::replace_in_book_chapters,
            commands::export_book_xlsx,
            commands::backup_sqlite_db,
            commands::restore_sqlite_db,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Novel Translator Studio");
}

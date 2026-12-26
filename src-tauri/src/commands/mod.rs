use crate::domain::models::{
    AiConfig, AppSettings, Book, BuiltPrompt, Chapter, ChapterSummary, CliCheckResult,
    CliProviderStatus, ExportResult, GlossaryExtractResult, GlossaryTerm, ImportResult,
    ModelOption, QaFixResult, ReplaceResult, StyleProfile, StyleSample, TocScanResult,
    TranslateResult,
};
use crate::services::ai_engine::{
    check_cli_provider, extract_glossary_from_chapter, fix_chapter_qa, list_available_models,
    list_cli_providers, pre_scan_book_glossary, translate_chapter,
};
use crate::services::exporter::export_mmnovel_xlsx;
use crate::services::cleaner::clean_text;
use crate::services::importer::{import_epub_file, import_from_url, import_raw_text, scan_book_toc};
use crate::services::prompt_builder::build_translation_prompt;
use crate::storage::db::Database;
use tauri::State;

#[tauri::command]
pub fn get_settings(db: State<'_, Database>) -> Result<AppSettings, String> {
    db.get_settings()
}

#[tauri::command]
pub fn update_settings(db: State<'_, Database>, settings: AppSettings) -> Result<AppSettings, String> {
    db.update_settings(&settings)
}

#[tauri::command]
pub fn add_junk_pattern(db: State<'_, Database>, pattern: String) -> Result<AppSettings, String> {
    db.add_junk_pattern(&pattern)
}

#[tauri::command]
pub fn list_style_profiles(db: State<'_, Database>) -> Result<Vec<StyleProfile>, String> {
    db.list_style_profiles()
}

#[tauri::command]
pub fn save_style_profile(
    db: State<'_, Database>,
    id: Option<String>,
    name: String,
    tags: Vec<String>,
    rules: String,
    pronoun_guide: String,
) -> Result<StyleProfile, String> {
    db.save_style_profile(id, name, tags, rules, pronoun_guide)
}

#[tauri::command]
pub fn delete_style_profile(db: State<'_, Database>, id: String) -> Result<(), String> {
    db.delete_style_profile(&id)
}

#[tauri::command]
pub fn add_style_sample(
    db: State<'_, Database>,
    profile_id: String,
    source_excerpt: String,
    translated_excerpt: String,
    note: String,
) -> Result<StyleSample, String> {
    db.add_style_sample(&profile_id, &source_excerpt, &translated_excerpt, &note)
}

#[tauri::command]
pub fn delete_style_sample(db: State<'_, Database>, id: String) -> Result<(), String> {
    db.delete_style_sample(&id)
}

#[tauri::command]
pub fn list_books(db: State<'_, Database>) -> Result<Vec<Book>, String> {
    db.list_books()
}

#[tauri::command]
pub fn save_book(
    db: State<'_, Database>,
    id: Option<String>,
    title: String,
    original_title: String,
    author: String,
    source_type: String,
    source_url: String,
    style_profile_ids: Vec<String>,
    custom_rules: String,
    allowlist: Vec<String>,
    rolling_summary: String,
) -> Result<Book, String> {
    db.save_book(
        id,
        title,
        original_title,
        author,
        source_type,
        source_url,
        style_profile_ids,
        custom_rules,
        allowlist,
        rolling_summary,
    )
}

#[tauri::command]
pub fn delete_book(db: State<'_, Database>, id: String) -> Result<(), String> {
    db.delete_book(&id)
}

#[tauri::command]
pub fn list_chapters(db: State<'_, Database>, book_id: String) -> Result<Vec<ChapterSummary>, String> {
    db.list_chapters(&book_id)
}

#[tauri::command]
pub fn get_chapter(db: State<'_, Database>, chapter_id: String) -> Result<Chapter, String> {
    db.get_chapter(&chapter_id)
}

#[tauri::command]
pub fn update_chapter(
    db: State<'_, Database>,
    chapter_id: String,
    title: String,
    source_text: String,
    translated_text: String,
    status: String,
) -> Result<Chapter, String> {
    db.update_chapter(&chapter_id, &title, &source_text, &translated_text, &status)
}

#[tauri::command]
pub fn reclean_chapter_source(db: State<'_, Database>, chapter_id: String) -> Result<(Chapter, usize), String> {
    let settings = db.get_settings()?;
    let chapter = db.get_chapter(&chapter_id)?;
    let cleaned = clean_text(&chapter.source_text, &settings.custom_junk_patterns);
    let updated = db.update_chapter(
        &chapter_id,
        &chapter.title,
        &cleaned.text,
        &chapter.translated_text,
        &chapter.status,
    )?;
    Ok((updated, cleaned.removed_lines))
}

#[tauri::command]
pub fn delete_chapter(db: State<'_, Database>, chapter_id: String) -> Result<(), String> {
    db.delete_chapter(&chapter_id)
}

#[tauri::command]
pub async fn import_chapter_url(
    db: State<'_, Database>,
    book_id: String,
    url: String,
    custom_title: Option<String>,
) -> Result<ImportResult, String> {
    import_from_url(&db, &book_id, &url, custom_title).await
}

#[tauri::command]
pub async fn scan_book_toc_cmd(url: String) -> Result<TocScanResult, String> {
    scan_book_toc(&url).await
}

#[tauri::command]
pub fn import_chapter_text(
    db: State<'_, Database>,
    book_id: String,
    title: String,
    raw_text: String,
) -> Result<ImportResult, String> {
    import_raw_text(&db, &book_id, &title, &raw_text)
}

#[tauri::command]
pub fn import_book_epub(
    db: State<'_, Database>,
    book_id: String,
    epub_path: String,
) -> Result<ImportResult, String> {
    import_epub_file(&db, &book_id, &epub_path)
}

#[tauri::command]
pub fn list_glossary(db: State<'_, Database>, book_id: String) -> Result<Vec<GlossaryTerm>, String> {
    db.list_glossary(&book_id)
}

#[tauri::command]
pub fn save_glossary_term(db: State<'_, Database>, term: GlossaryTerm) -> Result<GlossaryTerm, String> {
    db.save_glossary_term(term)
}

#[tauri::command]
pub fn delete_glossary_term(db: State<'_, Database>, id: String) -> Result<(), String> {
    db.delete_glossary_term(&id)
}

#[tauri::command]
pub fn build_chapter_prompt(db: State<'_, Database>, chapter_id: String) -> Result<BuiltPrompt, String> {
    build_translation_prompt(&db, &chapter_id)
}

#[tauri::command]
pub fn get_ai_config(db: State<'_, Database>) -> Result<AiConfig, String> {
    db.get_ai_config()
}

#[tauri::command]
pub fn update_ai_config(db: State<'_, Database>, config: AiConfig) -> Result<AiConfig, String> {
    db.update_ai_config(&config)
}

#[tauri::command]
pub fn list_ai_cli_providers() -> Vec<CliProviderStatus> {
    list_cli_providers()
}

#[tauri::command]
pub fn list_ai_models(db: State<'_, Database>, provider_kind: Option<String>, cli_provider: Option<String>, api_protocol: Option<String>) -> Result<Vec<ModelOption>, String> {
    let mut cfg = db.get_ai_config()?;
    if let Some(k) = provider_kind { cfg.provider_kind = k; }
    if let Some(p) = cli_provider { cfg.cli_provider = p; }
    if let Some(proto) = api_protocol { cfg.api_protocol = proto; }
    Ok(list_available_models(&cfg))
}

#[tauri::command]
pub fn check_ai_cli_provider(provider_id: String) -> Result<CliCheckResult, String> {
    check_cli_provider(&provider_id)
}

#[tauri::command]
pub async fn run_chapter_translation(
    db: State<'_, Database>,
    chapter_id: String,
) -> Result<TranslateResult, String> {
    translate_chapter(&db, &chapter_id).await
}

#[tauri::command]
pub async fn run_chapter_qa_fix(
    db: State<'_, Database>,
    chapter_id: String,
) -> Result<QaFixResult, String> {
    fix_chapter_qa(&db, &chapter_id).await
}

#[tauri::command]
pub async fn extract_chapter_glossary(
    db: State<'_, Database>,
    chapter_id: String,
    update_summary: bool,
) -> Result<GlossaryExtractResult, String> {
    extract_glossary_from_chapter(&db, &chapter_id, update_summary).await
}

#[tauri::command]
pub async fn prescan_book_glossary(
    db: State<'_, Database>,
    book_id: String,
    max_chapters: usize,
) -> Result<GlossaryExtractResult, String> {
    pre_scan_book_glossary(&db, &book_id, max_chapters).await
}

#[tauri::command]
pub fn approve_glossary_term(db: State<'_, Database>, id: String) -> Result<(), String> {
    db.approve_glossary_term(&id)
}

#[tauri::command]
pub fn approve_all_glossary(db: State<'_, Database>, book_id: String) -> Result<usize, String> {
    db.approve_all_glossary(&book_id)
}

#[tauri::command]
pub fn replace_in_book_chapters(
    db: State<'_, Database>,
    book_id: String,
    find_text: String,
    replace_text: String,
) -> Result<ReplaceResult, String> {
    let (updated_chapters, total_replacements) =
        db.replace_in_book_chapters(&book_id, &find_text, &replace_text)?;
    Ok(ReplaceResult {
        updated_chapters,
        total_replacements,
    })
}

#[tauri::command]
pub fn export_book_xlsx(
    db: State<'_, Database>,
    book_id: String,
    dest_path: String,
) -> Result<ExportResult, String> {
    export_mmnovel_xlsx(&db, &book_id, &dest_path)
}

#[tauri::command]
pub fn backup_sqlite_db(db: State<'_, Database>, dest_path: String) -> Result<(), String> {
    db.backup_to(&dest_path)
}

#[tauri::command]
pub fn restore_sqlite_db(db: State<'_, Database>, source_path: String) -> Result<(), String> {
    db.restore_from(&source_path)
}

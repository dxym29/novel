use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub global_rules: String,
    pub default_allowlist: Vec<String>,
    pub custom_junk_patterns: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StyleSample {
    pub id: String,
    pub profile_id: String,
    pub source_excerpt: String,
    pub translated_excerpt: String,
    pub note: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StyleProfile {
    pub id: String,
    pub name: String,
    pub tags: Vec<String>,
    pub rules: String,
    pub pronoun_guide: String,
    pub samples: Vec<StyleSample>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Book {
    pub id: String,
    pub title: String,
    pub original_title: String,
    pub author: String,
    pub source_type: String,
    pub source_url: String,
    pub style_profile_ids: Vec<String>,
    pub custom_rules: String,
    pub allowlist: Vec<String>,
    pub rolling_summary: String,
    pub chapter_count: i64,
    pub translated_count: i64,
    pub glossary_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChapterSummary {
    pub id: String,
    pub book_id: String,
    pub chapter_no: i64,
    pub title: String,
    pub status: String,
    pub qa_warning_count: i64,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chapter {
    pub id: String,
    pub book_id: String,
    pub chapter_no: i64,
    pub title: String,
    pub source_text: String,
    pub translated_text: String,
    pub status: String,
    pub source_url: String,
    pub qa_report: QaReport,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlossaryTerm {
    pub id: String,
    pub book_id: String,
    pub category: String,
    pub original: String,
    pub translation: String,
    pub gender: String,
    pub pronoun_self: String,
    pub pronoun_other: String,
    pub voice: String,
    pub note: String,
    pub sort_order: i64,
    #[serde(default = "default_glossary_status")]
    pub status: String, // "approved" | "auto"
}

fn default_glossary_status() -> String {
    "approved".to_string()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QaIssue {
    pub kind: String,
    pub token: String,
    pub line: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QaReport {
    pub english_count: usize,
    pub cjk_count: usize,
    pub issues: Vec<QaIssue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuiltPrompt {
    pub prompt: String,
    pub matched_glossary_count: usize,
    pub total_glossary_count: usize,
    pub matched_sample_count: usize,
    pub estimated_chars: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub imported_count: usize,
    pub skipped_count: usize,
    pub cleaned_junk_lines: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiConfig {
    pub provider_kind: String, // "cli" | "custom_api"
    pub cli_provider: String,  // "claude_code" | "codex" | "agy" | "qoder" | "opencode"
    pub cli_model: String,
    #[serde(default = "default_cli_effort")]
    pub cli_effort: String,    // "low" | "medium" | "high"
    pub api_protocol: String,  // "gemini" | "openai_compatible" | "anthropic"
    pub api_base_url: String,
    pub api_key: String,
    pub api_model: String,
}

fn default_cli_effort() -> String {
    "low".to_string()
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            provider_kind: "cli".to_string(),
            cli_provider: "agy".to_string(),
            cli_model: "gemini-4-hydrogen".to_string(),
            cli_effort: "low".to_string(),
            api_protocol: "gemini".to_string(),
            api_base_url: "https://generativelanguage.googleapis.com/v1beta".to_string(),
            api_key: String::new(),
            api_model: "gemini-2.5-flash".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelOption {
    pub id: String,
    pub label: String,
    pub supports_effort: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CliProviderStatus {
    pub id: String,
    pub label: String,
    pub binaries: Vec<String>,
    pub available: bool,
    pub binary_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CliCheckResult {
    pub id: String,
    pub available: bool,
    pub connected: bool,
    pub version: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslateResult {
    pub chapter: Chapter,
    pub matched_glossary_count: usize,
    pub matched_sample_count: usize,
    pub provider_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QaFixResult {
    pub chapter: Chapter,
    pub fixed_paragraphs: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlossaryExtractResult {
    pub added_count: usize,
    pub added_terms: Vec<GlossaryTerm>,
    pub updated_summary: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplaceResult {
    pub updated_chapters: usize,
    pub total_replacements: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub path: String,
    pub chapter_count: usize,
    pub glossary_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TocChapterItem {
    pub index: usize,
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TocScanResult {
    pub book_title: Option<String>,
    pub chapters: Vec<TocChapterItem>,
    pub warning: Option<String>,
}

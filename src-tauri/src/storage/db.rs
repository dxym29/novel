use crate::domain::models::{
    AiConfig, AppSettings, Book, Chapter, ChapterSummary, GlossaryTerm, StyleProfile, StyleSample,
};
use crate::services::qa::scan_translation;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use uuid::Uuid;

pub struct Database {
    db_path: PathBuf,
    conn: Mutex<Connection>,
}

const DEFAULT_GLOBAL_RULES: &str = "\
1. မြန်မာစာဖတ်သူများအတွက် သဘာဝကျပြီး ချောမွေ့သော ဝတ္ထုစာရေးဟန်ဖြင့် ဘာသာပြန်ပါ။ စက်ပြန်ဟန် (machine translation stiffness) ကို ရှောင်ပါ။
2. ၁၀၀% မြန်မာဘာသာဖြင့် ပြန်ဆိုပါ။ Allowlist ထဲတွင် မပါသော English စာလုံးများ၊ ကွင်းစကွင်းပိတ် English ရှင်းလင်းချက်များ (ဥပမာ (System), (Qi)) နှင့် တရုတ်/ဂျပန်/ကိုရီးယား စာလုံးများ လုံးဝ မချန်ပါနှင့်။
3. ဝဘ်ဆိုက်ကြော်ငြာစာသားများ၊ Watermark များ၊ Patreon/Donation တောင်းဆိုချက်များနှင့် Previous/Next chapter navigation စာသားများကို ချန်လှပ်ပါ။
4. ဇာတ်ကောင်များ၏ နာမ်စား (pronoun) နှင့် ပြောဟန် (voice) ကို ပေးထားသော Glossary နှင့် Genre Style အတိုင်း တသမတ်တည်း ထိန်းသိမ်းပါ။
5. မူရင်းအခန်း၏ စာပိုဒ်ဖွဲ့စည်းပုံနှင့် အဓိပ္ပာယ်ကို မပျောက်စေဘဲ ဖတ်ချင်စဖွယ် ဖြစ်အောင် ပြန်ဆိုပါ။";

impl Database {
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("Failed to create db dir: {e}"))?;
        }
        let conn = Connection::open(path).map_err(|e| format!("Failed to open SQLite db: {e}"))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA synchronous = NORMAL;",
        )
        .map_err(|e| format!("Failed to set SQLite pragmas: {e}"))?;

        let db = Self {
            db_path: path.to_path_buf(),
            conn: Mutex::new(conn),
        };
        db.migrate()?;
        db.seed_defaults()?;
        Ok(db)
    }

    fn migrate(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS app_settings (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                global_rules TEXT NOT NULL,
                default_allowlist_json TEXT NOT NULL,
                custom_junk_patterns_json TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS style_profiles (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                tags_json TEXT NOT NULL,
                rules TEXT NOT NULL,
                pronoun_guide TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS style_samples (
                id TEXT PRIMARY KEY,
                profile_id TEXT NOT NULL REFERENCES style_profiles(id) ON DELETE CASCADE,
                source_excerpt TEXT NOT NULL,
                translated_excerpt TEXT NOT NULL,
                note TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS books (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                original_title TEXT NOT NULL DEFAULT '',
                author TEXT NOT NULL DEFAULT '',
                source_type TEXT NOT NULL DEFAULT 'text',
                source_url TEXT NOT NULL DEFAULT '',
                style_profile_ids_json TEXT NOT NULL DEFAULT '[]',
                custom_rules TEXT NOT NULL DEFAULT '',
                allowlist_json TEXT NOT NULL DEFAULT '[]',
                rolling_summary TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS chapters (
                id TEXT PRIMARY KEY,
                book_id TEXT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
                chapter_no INTEGER NOT NULL,
                title TEXT NOT NULL DEFAULT '',
                source_text TEXT NOT NULL DEFAULT '',
                translated_text TEXT NOT NULL DEFAULT '',
                status TEXT NOT NULL DEFAULT 'draft',
                source_url TEXT NOT NULL DEFAULT '',
                qa_warning_count INTEGER NOT NULL DEFAULT 0,
                updated_at TEXT NOT NULL,
                UNIQUE(book_id, chapter_no)
            );

            CREATE TABLE IF NOT EXISTS glossary_terms (
                id TEXT PRIMARY KEY,
                book_id TEXT NOT NULL REFERENCES books(id) ON DELETE CASCADE,
                category TEXT NOT NULL,
                original TEXT NOT NULL,
                translation TEXT NOT NULL,
                gender TEXT NOT NULL DEFAULT '',
                pronoun_self TEXT NOT NULL DEFAULT '',
                pronoun_other TEXT NOT NULL DEFAULT '',
                voice TEXT NOT NULL DEFAULT '',
                note TEXT NOT NULL DEFAULT '',
                sort_order INTEGER NOT NULL DEFAULT 0,
                UNIQUE(book_id, category, original)
            );

            CREATE INDEX IF NOT EXISTS idx_chapters_book ON chapters(book_id, chapter_no);
            CREATE INDEX IF NOT EXISTS idx_glossary_book ON glossary_terms(book_id, category, sort_order);
            CREATE INDEX IF NOT EXISTS idx_samples_profile ON style_samples(profile_id);",
        )
        .map_err(|e| format!("DB migration failed: {e}"))?;

        // Additive migration for Phase 2 AI config column
        let has_ai_col: bool = conn
            .prepare("PRAGMA table_info(app_settings)")
            .and_then(|mut stmt| {
                let names: Vec<String> = stmt
                    .query_map([], |r| r.get::<_, String>(1))?
                    .filter_map(Result::ok)
                    .collect();
                Ok(names.iter().any(|n| n == "ai_config_json"))
            })
            .unwrap_or(false);
        if !has_ai_col {
            conn.execute(
                "ALTER TABLE app_settings ADD COLUMN ai_config_json TEXT NOT NULL DEFAULT '{}'",
                [],
            )
            .map_err(|e| format!("Failed adding ai_config_json column: {e}"))?;
        }

        // Additive migration for Phase 3 glossary auto/approved status
        let has_glossary_status: bool = conn
            .prepare("PRAGMA table_info(glossary_terms)")
            .and_then(|mut stmt| {
                let names: Vec<String> = stmt
                    .query_map([], |r| r.get::<_, String>(1))?
                    .filter_map(Result::ok)
                    .collect();
                Ok(names.iter().any(|n| n == "status"))
            })
            .unwrap_or(false);
        if !has_glossary_status {
            conn.execute(
                "ALTER TABLE glossary_terms ADD COLUMN status TEXT NOT NULL DEFAULT 'approved'",
                [],
            )
            .map_err(|e| format!("Failed adding glossary status column: {e}"))?;
        }
        Ok(())
    }

    fn seed_defaults(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        let now = Utc::now().to_rfc3339();

        let has_settings: i64 = conn
            .query_row("SELECT COUNT(*) FROM app_settings WHERE id = 1", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        if has_settings == 0 {
            let allowlist = serde_json::to_string(&vec!["HP", "MP", "XP", "Lv", "VIP", "OK"]).unwrap();
            let junk = serde_json::to_string(&Vec::<String>::new()).unwrap();
            conn.execute(
                "INSERT INTO app_settings (id, global_rules, default_allowlist_json, custom_junk_patterns_json, updated_at)
                 VALUES (1, ?1, ?2, ?3, ?4)",
                params![DEFAULT_GLOBAL_RULES, allowlist, junk, now],
            )
            .map_err(|e| e.to_string())?;
        }

        let profile_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM style_profiles", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        if profile_count == 0 {
            let defaults = [
                (
                    "Xianxia / Cultivation",
                    vec!["xianxia", "cultivation", "wuxia"],
                    "ရှေးခေတ်သိုင်းလောကနှင့် ကျင့်ကြံရေးဝတ္ထုဟန်ဖြင့် ခံ့ညားထည်ဝါစွာ ပြန်ဆိုပါ။ သိုင်းအဆင့်နှင့် ပညာရပ်အမည်များကို Glossary အတိုင်း တိကျစွာ ထိန်းသိမ်းပါ။",
                    "ကျုပ် / မင်း / ဂိုဏ်းတူအစ်ကို / ဆရာသခင် / သခင်လေး / ဤအဖိုးကြီး",
                ),
                (
                    "BL / Danmei",
                    vec!["bl", "danmei", "romance"],
                    "ဇာတ်ကောင်များကြား ခံစားချက်အတက်အကျ၊ စကားပြောဟန်နှင့် နူးညံ့သိမ်မွေ့သော အသုံးအနှုန်းများကို သဘာဝကျကျ ဖော်ကျူးပြန်ဆိုပါ။",
                    "ကိုယ် / မင်း / အစ်ကို / ကောကော / ရှစ်စွန်း (ဇာတ်ကောင်ဆက်ဆံရေးအလိုက် ညှိပါ)",
                ),
                (
                    "Modern Drama",
                    vec!["drama", "modern", "slice-of-life"],
                    "ခေတ်သစ်မြန်မာစကားပြောဟန်ဖြင့် သွက်လက်သဘာဝကျစွာ ပြန်ဆိုပါ။ စကားပြောခန်းများတွင် စာဟန်မဆန်စေဘဲ တကယ့်စကားပြောအတိုင်း ရေးပါ။",
                    "ကျွန်တော် / ကျွန်မ / ငါ / နင် / ခင်ဗျား / ရှင်",
                ),
                (
                    "System / LitRPG",
                    vec!["system", "litrpg", "game"],
                    "System notification များနှင့် status panel များကို ရှင်းလင်းကျစ်လျစ်စွာ ဖော်ပြပါ။ တိုက်ပွဲအခန်းများကို အရှိန်အဟုန်ပြင်းပြင်းဖြင့် ပြန်ဆိုပါ။",
                    "Host → အိမ်ရှင် / System → စနစ် (Book Allowlist ရှိပါက HP, MP, Lv ထားနိုင်)",
                ),
            ];
            for (name, tags, rules, pronoun_guide) in defaults {
                let id = Uuid::new_v4().to_string();
                let tags_json = serde_json::to_string(&tags).unwrap();
                conn.execute(
                    "INSERT INTO style_profiles (id, name, tags_json, rules, pronoun_guide, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![id, name, tags_json, rules, pronoun_guide, now],
                )
                .map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    // ---- Settings ----
    pub fn get_settings(&self) -> Result<AppSettings, String> {
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        conn.query_row(
            "SELECT global_rules, default_allowlist_json, custom_junk_patterns_json FROM app_settings WHERE id = 1",
            [],
            |row| {
                let global_rules: String = row.get(0)?;
                let allow_json: String = row.get(1)?;
                let junk_json: String = row.get(2)?;
                Ok(AppSettings {
                    global_rules,
                    default_allowlist: serde_json::from_str(&allow_json).unwrap_or_default(),
                    custom_junk_patterns: serde_json::from_str(&junk_json).unwrap_or_default(),
                })
            },
        )
        .map_err(|e| e.to_string())
    }

    pub fn update_settings(&self, settings: &AppSettings) -> Result<AppSettings, String> {
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        let now = Utc::now().to_rfc3339();
        let allow_json = serde_json::to_string(&settings.default_allowlist).map_err(|e| e.to_string())?;
        let junk_json = serde_json::to_string(&settings.custom_junk_patterns).map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE app_settings SET global_rules = ?1, default_allowlist_json = ?2, custom_junk_patterns_json = ?3, updated_at = ?4 WHERE id = 1",
            params![settings.global_rules, allow_json, junk_json, now],
        )
        .map_err(|e| e.to_string())?;
        Ok(settings.clone())
    }

    pub fn add_junk_pattern(&self, pattern: &str) -> Result<AppSettings, String> {
        let trimmed = pattern.trim();
        if trimmed.is_empty() {
            return self.get_settings();
        }
        let mut settings = self.get_settings()?;
        if !settings.custom_junk_patterns.iter().any(|p| p.eq_ignore_ascii_case(trimmed)) {
            settings.custom_junk_patterns.push(trimmed.to_string());
        }
        self.update_settings(&settings)
    }

    pub fn get_ai_config(&self) -> Result<AiConfig, String> {
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        let raw: String = conn
            .query_row("SELECT ai_config_json FROM app_settings WHERE id = 1", [], |r| r.get(0))
            .unwrap_or_else(|_| "{}".to_string());
        Ok(serde_json::from_str::<AiConfig>(&raw).unwrap_or_default())
    }

    pub fn update_ai_config(&self, config: &AiConfig) -> Result<AiConfig, String> {
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        let now = Utc::now().to_rfc3339();
        let json = serde_json::to_string(config).map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE app_settings SET ai_config_json = ?1, updated_at = ?2 WHERE id = 1",
            params![json, now],
        )
        .map_err(|e| e.to_string())?;
        Ok(config.clone())
    }

    // ---- Style Profiles & Samples ----
    pub fn list_style_profiles(&self) -> Result<Vec<StyleProfile>, String> {
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        let mut stmt = conn
            .prepare("SELECT id, name, tags_json, rules, pronoun_guide, updated_at FROM style_profiles ORDER BY name ASC")
            .map_err(|e| e.to_string())?;
        let profiles: Vec<StyleProfile> = stmt
            .query_map([], |row| {
                let tags_json: String = row.get(2)?;
                Ok(StyleProfile {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    tags: serde_json::from_str(&tags_json).unwrap_or_default(),
                    rules: row.get(3)?,
                    pronoun_guide: row.get(4)?,
                    samples: Vec::new(),
                    updated_at: row.get(5)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;

        let mut sample_stmt = conn
            .prepare("SELECT id, profile_id, source_excerpt, translated_excerpt, note, created_at FROM style_samples ORDER BY created_at DESC")
            .map_err(|e| e.to_string())?;
        let all_samples: Vec<StyleSample> = sample_stmt
            .query_map([], |row| {
                Ok(StyleSample {
                    id: row.get(0)?,
                    profile_id: row.get(1)?,
                    source_excerpt: row.get(2)?,
                    translated_excerpt: row.get(3)?,
                    note: row.get(4)?,
                    created_at: row.get(5)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;

        let mut out = profiles;
        for profile in &mut out {
            profile.samples = all_samples
                .iter()
                .filter(|s| s.profile_id == profile.id)
                .cloned()
                .collect();
        }
        Ok(out)
    }

    pub fn save_style_profile(
        &self,
        id: Option<String>,
        name: String,
        tags: Vec<String>,
        rules: String,
        pronoun_guide: String,
    ) -> Result<StyleProfile, String> {
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        let now = Utc::now().to_rfc3339();
        let profile_id = id.filter(|s| !s.is_empty()).unwrap_or_else(|| Uuid::new_v4().to_string());
        let clean_tags: Vec<String> = tags
            .into_iter()
            .map(|t| t.trim().to_lowercase())
            .filter(|t| !t.is_empty())
            .collect();
        let tags_json = serde_json::to_string(&clean_tags).map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO style_profiles (id, name, tags_json, rules, pronoun_guide, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, tags_json = excluded.tags_json,
               rules = excluded.rules, pronoun_guide = excluded.pronoun_guide, updated_at = excluded.updated_at",
            params![profile_id, name.trim(), tags_json, rules, pronoun_guide, now],
        )
        .map_err(|e| e.to_string())?;
        drop(conn);
        self.list_style_profiles()?
            .into_iter()
            .find(|p| p.id == profile_id)
            .ok_or_else(|| "Style profile not found after save".to_string())
    }

    pub fn delete_style_profile(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        conn.execute("DELETE FROM style_profiles WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn add_style_sample(
        &self,
        profile_id: &str,
        source_excerpt: &str,
        translated_excerpt: &str,
        note: &str,
    ) -> Result<StyleSample, String> {
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO style_samples (id, profile_id, source_excerpt, translated_excerpt, note, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, profile_id, source_excerpt.trim(), translated_excerpt.trim(), note.trim(), now],
        )
        .map_err(|e| e.to_string())?;
        Ok(StyleSample {
            id,
            profile_id: profile_id.to_string(),
            source_excerpt: source_excerpt.trim().to_string(),
            translated_excerpt: translated_excerpt.trim().to_string(),
            note: note.trim().to_string(),
            created_at: now,
        })
    }

    pub fn delete_style_sample(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        conn.execute("DELETE FROM style_samples WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    // ---- Books ----
    pub fn list_books(&self) -> Result<Vec<Book>, String> {
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        let mut stmt = conn
            .prepare(
                "SELECT b.id, b.title, b.original_title, b.author, b.source_type, b.source_url,
                        b.style_profile_ids_json, b.custom_rules, b.allowlist_json, b.rolling_summary,
                        b.created_at, b.updated_at,
                        (SELECT COUNT(*) FROM chapters c WHERE c.book_id = b.id) AS chapter_count,
                        (SELECT COUNT(*) FROM chapters c WHERE c.book_id = b.id AND length(trim(c.translated_text)) > 0) AS translated_count,
                        (SELECT COUNT(*) FROM glossary_terms g WHERE g.book_id = b.id) AS glossary_count
                 FROM books b ORDER BY b.updated_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                let profiles_json: String = row.get(6)?;
                let allow_json: String = row.get(8)?;
                Ok(Book {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    original_title: row.get(2)?,
                    author: row.get(3)?,
                    source_type: row.get(4)?,
                    source_url: row.get(5)?,
                    style_profile_ids: serde_json::from_str(&profiles_json).unwrap_or_default(),
                    custom_rules: row.get(7)?,
                    allowlist: serde_json::from_str(&allow_json).unwrap_or_default(),
                    rolling_summary: row.get(9)?,
                    created_at: row.get(10)?,
                    updated_at: row.get(11)?,
                    chapter_count: row.get(12)?,
                    translated_count: row.get(13)?,
                    glossary_count: row.get(14)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    }

    pub fn get_book(&self, id: &str) -> Result<Book, String> {
        self.list_books()?
            .into_iter()
            .find(|b| b.id == id)
            .ok_or_else(|| "Book not found".to_string())
    }

    pub fn save_book(
        &self,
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
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        let now = Utc::now().to_rfc3339();
        let book_id = id.filter(|s| !s.is_empty()).unwrap_or_else(|| Uuid::new_v4().to_string());
        let profiles_json = serde_json::to_string(&style_profile_ids).map_err(|e| e.to_string())?;
        let allow_json = serde_json::to_string(&allowlist).map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO books (id, title, original_title, author, source_type, source_url, style_profile_ids_json, custom_rules, allowlist_json, rolling_summary, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11)
             ON CONFLICT(id) DO UPDATE SET title = excluded.title, original_title = excluded.original_title,
               author = excluded.author, source_type = excluded.source_type, source_url = excluded.source_url,
               style_profile_ids_json = excluded.style_profile_ids_json, custom_rules = excluded.custom_rules,
               allowlist_json = excluded.allowlist_json, rolling_summary = excluded.rolling_summary,
               updated_at = excluded.updated_at",
            params![
                book_id,
                title.trim(),
                original_title.trim(),
                author.trim(),
                source_type,
                source_url.trim(),
                profiles_json,
                custom_rules,
                allow_json,
                rolling_summary,
                now
            ],
        )
        .map_err(|e| e.to_string())?;
        drop(conn);
        self.get_book(&book_id)
    }

    pub fn delete_book(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        conn.execute("DELETE FROM books WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    // ---- Chapters ----
    pub fn list_chapters(&self, book_id: &str) -> Result<Vec<ChapterSummary>, String> {
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        let mut stmt = conn
            .prepare(
                "SELECT id, book_id, chapter_no, title, status, qa_warning_count, updated_at
                 FROM chapters WHERE book_id = ?1 ORDER BY chapter_no ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![book_id], |row| {
                Ok(ChapterSummary {
                    id: row.get(0)?,
                    book_id: row.get(1)?,
                    chapter_no: row.get(2)?,
                    title: row.get(3)?,
                    status: row.get(4)?,
                    qa_warning_count: row.get(5)?,
                    updated_at: row.get(6)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    }

    pub fn next_chapter_no(&self, book_id: &str) -> Result<i64, String> {
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        let max_no: Option<i64> = conn
            .query_row(
                "SELECT MAX(chapter_no) FROM chapters WHERE book_id = ?1",
                params![book_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        Ok(max_no.unwrap_or(0) + 1)
    }

    pub fn get_chapter(&self, chapter_id: &str) -> Result<Chapter, String> {
        let settings = self.get_settings()?;
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        let (book_id, chapter_no, title, source_text, translated_text, status, source_url, updated_at): (
            String,
            i64,
            String,
            String,
            String,
            String,
            String,
            String,
        ) = conn
            .query_row(
                "SELECT book_id, chapter_no, title, source_text, translated_text, status, source_url, updated_at
                 FROM chapters WHERE id = ?1",
                params![chapter_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)),
            )
            .map_err(|e| e.to_string())?;
        let book_allow_json: String = conn
            .query_row("SELECT allowlist_json FROM books WHERE id = ?1", params![book_id], |r| r.get(0))
            .unwrap_or_else(|_| "[]".to_string());
        let mut combined_allow = settings.default_allowlist;
        let book_allow: Vec<String> = serde_json::from_str(&book_allow_json).unwrap_or_default();
        combined_allow.extend(book_allow);
        let qa_report = scan_translation(&translated_text, &combined_allow);

        Ok(Chapter {
            id: chapter_id.to_string(),
            book_id,
            chapter_no,
            title,
            source_text,
            translated_text,
            status,
            source_url,
            qa_report,
            updated_at,
        })
    }

    pub fn insert_chapter(
        &self,
        book_id: &str,
        chapter_no: i64,
        title: &str,
        source_text: &str,
        source_url: &str,
    ) -> Result<String, String> {
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO chapters (id, book_id, chapter_no, title, source_text, translated_text, status, source_url, qa_warning_count, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, '', 'draft', ?6, 0, ?7)",
            params![id, book_id, chapter_no, title.trim(), source_text, source_url.trim(), now],
        )
        .map_err(|e| e.to_string())?;
        conn.execute("UPDATE books SET updated_at = ?1 WHERE id = ?2", params![now, book_id])
            .map_err(|e| e.to_string())?;
        Ok(id)
    }

    pub fn update_chapter(
        &self,
        chapter_id: &str,
        title: &str,
        source_text: &str,
        translated_text: &str,
        status: &str,
    ) -> Result<Chapter, String> {
        let settings = self.get_settings()?;
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        let book_id: String = conn
            .query_row("SELECT book_id FROM chapters WHERE id = ?1", params![chapter_id], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        let book_allow_json: String = conn
            .query_row("SELECT allowlist_json FROM books WHERE id = ?1", params![book_id], |r| r.get(0))
            .unwrap_or_else(|_| "[]".to_string());
        let mut combined_allow = settings.default_allowlist;
        let book_allow: Vec<String> = serde_json::from_str(&book_allow_json).unwrap_or_default();
        combined_allow.extend(book_allow);

        let qa = scan_translation(translated_text, &combined_allow);
        let warning_count = (qa.english_count + qa.cjk_count) as i64;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE chapters SET title = ?1, source_text = ?2, translated_text = ?3, status = ?4, qa_warning_count = ?5, updated_at = ?6 WHERE id = ?7",
            params![title.trim(), source_text, translated_text, status, warning_count, now, chapter_id],
        )
        .map_err(|e| e.to_string())?;
        conn.execute("UPDATE books SET updated_at = ?1 WHERE id = ?2", params![now, book_id])
            .map_err(|e| e.to_string())?;
        drop(conn);
        self.get_chapter(chapter_id)
    }

    pub fn get_previous_chapter_tail(&self, book_id: &str, chapter_no: i64) -> Result<Option<String>, String> {
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        let prev_text: Option<String> = conn
            .query_row(
                "SELECT translated_text FROM chapters WHERE book_id = ?1 AND chapter_no < ?2 AND length(trim(translated_text)) > 0 ORDER BY chapter_no DESC LIMIT 1",
                params![book_id, chapter_no],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        Ok(prev_text.map(|text| {
            let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
            let start = lines.len().saturating_sub(4);
            lines[start..].join("\n")
        }))
    }

    pub fn delete_chapter(&self, chapter_id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        conn.execute("DELETE FROM chapters WHERE id = ?1", params![chapter_id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    // ---- Glossary ----
    pub fn list_glossary(&self, book_id: &str) -> Result<Vec<GlossaryTerm>, String> {
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        let mut stmt = conn
            .prepare(
                "SELECT id, book_id, category, original, translation, gender, pronoun_self, pronoun_other, voice, note, sort_order, status
                 FROM glossary_terms WHERE book_id = ?1 ORDER BY CASE WHEN status = 'auto' THEN 0 ELSE 1 END, category ASC, sort_order ASC, original ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![book_id], |row| {
                Ok(GlossaryTerm {
                    id: row.get(0)?,
                    book_id: row.get(1)?,
                    category: row.get(2)?,
                    original: row.get(3)?,
                    translation: row.get(4)?,
                    gender: row.get(5)?,
                    pronoun_self: row.get(6)?,
                    pronoun_other: row.get(7)?,
                    voice: row.get(8)?,
                    note: row.get(9)?,
                    sort_order: row.get(10)?,
                    status: row.get(11)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    }

    pub fn save_glossary_term(&self, term: GlossaryTerm) -> Result<GlossaryTerm, String> {
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        let id = if term.id.is_empty() {
            Uuid::new_v4().to_string()
        } else {
            term.id.clone()
        };
        let status = if term.status == "auto" { "auto" } else { "approved" };
        conn.execute(
            "INSERT INTO glossary_terms (id, book_id, category, original, translation, gender, pronoun_self, pronoun_other, voice, note, sort_order, status)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(id) DO UPDATE SET category = excluded.category, original = excluded.original,
               translation = excluded.translation, gender = excluded.gender, pronoun_self = excluded.pronoun_self,
               pronoun_other = excluded.pronoun_other, voice = excluded.voice, note = excluded.note,
               sort_order = excluded.sort_order, status = excluded.status",
            params![
                id,
                term.book_id,
                term.category,
                term.original.trim(),
                term.translation.trim(),
                term.gender.trim(),
                term.pronoun_self.trim(),
                term.pronoun_other.trim(),
                term.voice.trim(),
                term.note.trim(),
                term.sort_order,
                status
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(GlossaryTerm {
            id,
            status: status.to_string(),
            ..term
        })
    }

    pub fn insert_auto_glossary_term(&self, term: GlossaryTerm) -> Result<Option<GlossaryTerm>, String> {
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        let id = Uuid::new_v4().to_string();
        let inserted = conn
            .execute(
                "INSERT OR IGNORE INTO glossary_terms (id, book_id, category, original, translation, gender, pronoun_self, pronoun_other, voice, note, sort_order, status)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'auto')",
                params![
                    id,
                    term.book_id,
                    term.category,
                    term.original.trim(),
                    term.translation.trim(),
                    term.gender.trim(),
                    term.pronoun_self.trim(),
                    term.pronoun_other.trim(),
                    term.voice.trim(),
                    term.note.trim(),
                    term.sort_order
                ],
            )
            .map_err(|e| e.to_string())?;
        if inserted > 0 {
            Ok(Some(GlossaryTerm {
                id,
                status: "auto".to_string(),
                ..term
            }))
        } else {
            Ok(None)
        }
    }

    pub fn approve_glossary_term(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        conn.execute("UPDATE glossary_terms SET status = 'approved' WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn approve_all_glossary(&self, book_id: &str) -> Result<usize, String> {
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        let count = conn
            .execute(
                "UPDATE glossary_terms SET status = 'approved' WHERE book_id = ?1 AND status = 'auto'",
                params![book_id],
            )
            .map_err(|e| e.to_string())?;
        Ok(count)
    }

    pub fn update_book_summary(&self, book_id: &str, summary: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE books SET rolling_summary = ?1, updated_at = ?2 WHERE id = ?3",
            params![summary.trim(), now, book_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn replace_in_book_chapters(
        &self,
        book_id: &str,
        find_text: &str,
        replace_text: &str,
    ) -> Result<(usize, usize), String> {
        let needle = find_text.trim();
        if needle.is_empty() || needle == replace_text {
            return Ok((0, 0));
        }
        let settings = self.get_settings()?;
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        let book_allow_json: String = conn
            .query_row("SELECT allowlist_json FROM books WHERE id = ?1", params![book_id], |r| r.get(0))
            .unwrap_or_else(|_| "[]".to_string());
        let mut combined_allow = settings.default_allowlist;
        let book_allow: Vec<String> = serde_json::from_str(&book_allow_json).unwrap_or_default();
        combined_allow.extend(book_allow);

        let mut stmt = conn
            .prepare("SELECT id, translated_text FROM chapters WHERE book_id = ?1 AND length(translated_text) > 0")
            .map_err(|e| e.to_string())?;
        let rows: Vec<(String, String)> = stmt
            .query_map(params![book_id], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        drop(stmt);

        let now = Utc::now().to_rfc3339();
        let mut updated_chapters = 0usize;
        let mut total_replacements = 0usize;
        for (ch_id, text) in rows {
            let count = text.matches(needle).count();
            if count == 0 {
                continue;
            }
            let next = text.replace(needle, replace_text);
            let qa = scan_translation(&next, &combined_allow);
            let warn = (qa.english_count + qa.cjk_count) as i64;
            conn.execute(
                "UPDATE chapters SET translated_text = ?1, qa_warning_count = ?2, updated_at = ?3 WHERE id = ?4",
                params![next, warn, now, ch_id],
            )
            .map_err(|e| e.to_string())?;
            updated_chapters += 1;
            total_replacements += count;
        }
        Ok((updated_chapters, total_replacements))
    }

    pub fn list_chapters_full(&self, book_id: &str) -> Result<Vec<(i64, String, String, String)>, String> {
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        let mut stmt = conn
            .prepare(
                "SELECT chapter_no, title, source_text, translated_text FROM chapters WHERE book_id = ?1 ORDER BY chapter_no ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![book_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    }

    pub fn backup_to(&self, dest_path: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        if Path::new(dest_path).exists() {
            std::fs::remove_file(dest_path).map_err(|e| format!("Cannot overwrite backup file: {e}"))?;
        }
        conn.execute("VACUUM INTO ?1", params![dest_path])
            .map_err(|e| format!("SQLite backup failed: {e}"))?;
        Ok(())
    }

    pub fn restore_from(&self, source_path: &str) -> Result<(), String> {
        let src = Path::new(source_path);
        if !src.is_file() {
            return Err("Selected backup file does not exist.".to_string());
        }
        // Validate backup file before touching the active database.
        {
            let probe = Connection::open(src).map_err(|e| format!("Invalid SQLite file: {e}"))?;
            let valid_tables: i64 = probe
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name IN ('app_settings', 'books', 'chapters')",
                    [],
                    |r| r.get(0),
                )
                .map_err(|e| format!("Not a valid Translator Studio backup: {e}"))?;
            if valid_tables < 3 {
                return Err("This file is not a valid Novel Translator Studio database backup.".to_string());
            }
        }

        {
            let mut guard = self.conn.lock().map_err(|_| "DB lock poisoned")?;
            // Release file handles on the active SQLite file before overwriting.
            let placeholder = Connection::open_in_memory().map_err(|e| e.to_string())?;
            let old = std::mem::replace(&mut *guard, placeholder);
            drop(old);

            for suffix in ["-wal", "-shm"] {
                let sidecar = PathBuf::from(format!("{}{}", self.db_path.to_string_lossy(), suffix));
                if sidecar.exists() {
                    let _ = std::fs::remove_file(&sidecar);
                }
            }
            std::fs::copy(src, &self.db_path)
                .map_err(|e| format!("Failed restoring database file: {e}"))?;

            let reopened = Connection::open(&self.db_path)
                .map_err(|e| format!("Failed reopening restored database: {e}"))?;
            reopened
                .execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON; PRAGMA synchronous = NORMAL;")
                .map_err(|e| format!("Failed configuring restored database: {e}"))?;
            *guard = reopened;
        }

        self.migrate()?;
        self.seed_defaults()?;
        Ok(())
    }

    pub fn delete_glossary_term(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "DB lock poisoned")?;
        conn.execute("DELETE FROM glossary_terms WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

use crate::domain::models::ExportResult;
use crate::storage::db::Database;
use rust_xlsxwriter::Workbook;

fn slugify(input: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in input.trim().to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "novel-export".to_string()
    } else {
        trimmed
    }
}

fn map_term_type(category: &str) -> &'static str {
    match category {
        "characters" => "character",
        "cultivation_ranks" => "rank",
        "skills" => "skill",
        "locations" => "location",
        "organizations" => "organization",
        "items" => "item",
        _ => "other",
    }
}

pub fn export_mmnovel_xlsx(db: &Database, book_id: &str, dest_path: &str) -> Result<ExportResult, String> {
    let book = db.get_book(book_id)?;
    let profiles = db.list_style_profiles()?;
    let chapters = db.list_chapters_full(book_id)?;
    let glossary = db.list_glossary(book_id)?;

    let genre_names: Vec<String> = profiles
        .into_iter()
        .filter(|p| book.style_profile_ids.contains(&p.id))
        .map(|p| p.name)
        .collect();

    let mut workbook = Workbook::new();

    // Sheet 1: Novel (matches MM Novel Comic /admin/import-export)
    let novel_sheet = workbook.add_worksheet();
    novel_sheet.set_name("Novel").map_err(|e| e.to_string())?;
    novel_sheet.write_string(0, 0, "field").map_err(|e| e.to_string())?;
    novel_sheet.write_string(0, 1, "value").map_err(|e| e.to_string())?;

    let novel_slug = slugify(if book.original_title.is_empty() {
        &book.title
    } else {
        &book.original_title
    });
    let novel_rows = [
        ("title", book.title.as_str()),
        ("slug", novel_slug.as_str()),
        ("originalTitle", book.original_title.as_str()),
        ("author", book.author.as_str()),
        ("description", book.rolling_summary.as_str()),
        ("coverUrl", ""),
        ("status", "ONGOING"),
        ("isPublished", "false"),
    ];
    for (idx, (field, value)) in novel_rows.iter().enumerate() {
        let row = (idx + 1) as u32;
        novel_sheet.write_string(row, 0, *field).map_err(|e| e.to_string())?;
        novel_sheet.write_string(row, 1, *value).map_err(|e| e.to_string())?;
    }
    let genres_str = genre_names.join(", ");
    novel_sheet.write_string(9, 0, "genres").map_err(|e| e.to_string())?;
    novel_sheet.write_string(9, 1, &genres_str).map_err(|e| e.to_string())?;

    // Sheet 2: Chapters (chapterNo, title, content, publishImmediately)
    let ch_sheet = workbook.add_worksheet();
    ch_sheet.set_name("Chapters").map_err(|e| e.to_string())?;
    for (col, header) in ["chapterNo", "title", "content", "publishImmediately"].iter().enumerate() {
        ch_sheet.write_string(0, col as u16, *header).map_err(|e| e.to_string())?;
    }
    let mut exported_chapters = 0usize;
    for (chapter_no, title, _source, translated) in chapters {
        if translated.trim().is_empty() {
            continue;
        }
        exported_chapters += 1;
        let row = exported_chapters as u32;
        ch_sheet.write_number(row, 0, chapter_no as f64).map_err(|e| e.to_string())?;
        ch_sheet.write_string(row, 1, &title).map_err(|e| e.to_string())?;
        ch_sheet.write_string(row, 2, &translated).map_err(|e| e.to_string())?;
        ch_sheet.write_string(row, 3, "false").map_err(|e| e.to_string())?;
    }

    // Sheet 3: Glossary (sourceTerm, translatedTerm, termType, note, characterVoice)
    let g_sheet = workbook.add_worksheet();
    g_sheet.set_name("Glossary").map_err(|e| e.to_string())?;
    for (col, header) in ["sourceTerm", "translatedTerm", "termType", "note", "characterVoice"]
        .iter()
        .enumerate()
    {
        g_sheet.write_string(0, col as u16, *header).map_err(|e| e.to_string())?;
    }
    for (idx, term) in glossary.iter().enumerate() {
        let row = (idx + 1) as u32;
        let voice = [term.pronoun_self.as_str(), term.pronoun_other.as_str(), term.voice.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        g_sheet.write_string(row, 0, &term.original).map_err(|e| e.to_string())?;
        g_sheet.write_string(row, 1, &term.translation).map_err(|e| e.to_string())?;
        g_sheet.write_string(row, 2, map_term_type(&term.category)).map_err(|e| e.to_string())?;
        g_sheet.write_string(row, 3, &term.note).map_err(|e| e.to_string())?;
        g_sheet.write_string(row, 4, &voice).map_err(|e| e.to_string())?;
    }

    workbook.save(dest_path).map_err(|e| format!("Failed saving Excel file: {e}"))?;

    Ok(ExportResult {
        path: dest_path.to_string(),
        chapter_count: exported_chapters,
        glossary_count: glossary.len(),
    })
}

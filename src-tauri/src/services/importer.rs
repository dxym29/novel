use crate::domain::models::{ImportResult, TocChapterItem, TocScanResult};
use crate::services::cleaner::{clean_text, extract_text_from_html};
use crate::storage::db::Database;
use regex::Regex;
use roxmltree::Document;
use scraper::{Html, Selector};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use zip::ZipArchive;

fn looks_like_bot_challenge(status: u16, html: &str) -> bool {
    let lower = html.to_lowercase();
    if status == 403 || status == 503 {
        if lower.contains("cloudflare")
            || lower.contains("just a moment")
            || lower.contains("attention required")
            || lower.contains("cf-browser-verification")
            || lower.contains("turnstile")
            || lower.contains("captcha")
        {
            return true;
        }
    }
    lower.contains("<title>just a moment")
        || lower.contains("cf-challenge-running")
        || lower.contains("challenges.cloudflare.com")
}

fn extract_chapter_number(title: &str) -> Option<f64> {
    let re = Regex::new(r"(?i)(?:chapter|ch\.?|ep\.?|episode|#)\s*(\d+(?:\.\d+)?)").ok()?;
    if let Some(cap) = re.captures(title) {
        return cap.get(1)?.as_str().parse::<f64>().ok();
    }
    let lead = Regex::new(r"^\s*(\d+(?:\.\d+)?)\b").ok()?;
    lead.captures(title)
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse::<f64>().ok())
}

pub fn parse_toc_from_html(base_url: &str, html: &str) -> TocScanResult {
    let doc = Html::parse_document(html);
    let parsed_base = reqwest::Url::parse(base_url).ok();

    let book_title = ["h1", ".novel-title", ".book-title", "title"]
        .iter()
        .filter_map(|sel| Selector::parse(sel).ok())
        .find_map(|sel| {
            doc.select(&sel).next().map(|el| {
                el.text()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            })
        })
        .filter(|t| !t.is_empty());

    let selectors = [
        "#chapters tbody tr a[href]",
        ".list-chapter a[href]",
        "#list-chapter a[href]",
        ".chapter-list a[href]",
        "ul.chapter-list a[href]",
        ".wp-manga-chapter a[href]",
        "ul.main a[href]",
        ".eplister a[href]",
        ".toc_a[href]",
        ".volume-item a[href]",
        ".catalog-list a[href]",
        "a[href]",
    ];

    let chapter_url_re = Regex::new(
        r"(?i)(/chapter|/ch[-_]|chapter[-_]|/episode|/ep[-_]|/book/\d+/[^/?#]+)",
    )
    .unwrap();
    let chapter_text_re =
        Regex::new(r"(?i)^(?:chapter|ch\.?|prologue|epilogue|episode|part|vol\.?|\d+[\.\:\s])")
            .unwrap();
    let range_pagination_re = Regex::new(r"^\s*\d+\s*[-–~]\s*\d+\s*$").unwrap();
    let cta_title_re = Regex::new(
        r"(?i)^(?:read\s*now|start\s*reading|read\s*first|continue\s*reading|first\s*chapter|latest\s*chapter|last\s*chapter|read\s*latest|read\s*chapter|table\s*of\s*contents|all\s*chapters)$",
    )
    .unwrap();
    let noise_url_re = Regex::new(
        r"(?i)(/genre/|/genres/|/tag/|/tags/|/category/|/categories/|/ranking|/search|/login|/register|/author/|/novel-list|/book-list|\?page=|/page/\d+)",
    )
    .unwrap();

    let mut raw_items: Vec<(String, String)> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for (idx, sel_str) in selectors.iter().enumerate() {
        let Ok(sel) = Selector::parse(sel_str) else {
            continue;
        };
        let is_fallback = idx == selectors.len() - 1;
        let mut found_here = Vec::new();

        for a in doc.select(&sel) {
            let Some(href) = a.value().attr("href") else {
                continue;
            };
            let href = href.trim();
            if href.is_empty()
                || href.starts_with('#')
                || href.starts_with("javascript:")
                || href.starts_with("mailto:")
            {
                continue;
            }
            let full_url = match &parsed_base {
                Some(base) => match base.join(href) {
                    Ok(u) => u.to_string(),
                    Err(_) => continue,
                },
                None => href.to_string(),
            };
            if full_url == base_url {
                continue;
            }

            let text = a
                .text()
                .collect::<Vec<_>>()
                .join(" ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            let title = if !text.is_empty() {
                text
            } else {
                a.value()
                    .attr("title")
                    .unwrap_or("")
                    .trim()
                    .to_string()
            };
            if title.is_empty() || title.len() > 220 {
                continue;
            }
            if range_pagination_re.is_match(&title)
                || cta_title_re.is_match(&title)
                || noise_url_re.is_match(&full_url)
            {
                continue;
            }

            if is_fallback {
                let url_matches = chapter_url_re.is_match(&full_url);
                let text_matches = chapter_text_re.is_match(&title);
                if !url_matches && !text_matches {
                    continue;
                }
            }

            if seen.insert(full_url.clone()) {
                found_here.push((title, full_url));
            }
        }

        if !found_here.is_empty() {
            raw_items = found_here;
            break;
        }
    }

    // Drop misplaced "Latest Chapter" banner links that appear at the top of an ascending TOC
    // (e.g. [Ch.700, Ch.1, Ch.2, Ch.3...] or [Ch.1, Ch.700, Ch.2, Ch.3...]).
    if raw_items.len() >= 5 {
        let mut to_remove = Vec::new();
        let nums: Vec<Option<f64>> = raw_items
            .iter()
            .map(|(t, _)| extract_chapter_number(t))
            .collect();
        for i in 0..3.min(raw_items.len()) {
            let Some(cur) = nums[i] else { continue };
            let next_two: Vec<f64> = nums[i + 1..]
                .iter()
                .filter_map(|n| *n)
                .take(2)
                .collect();
            if next_two.len() == 2 && next_two[0] < next_two[1] && cur > next_two[0] + 5.0 {
                to_remove.push(i);
            }
        }
        for idx in to_remove.into_iter().rev() {
            raw_items.remove(idx);
        }
    }

    // Many WordPress/Madara novel sites list newest chapters first — normalize to ascending order.
    if raw_items.len() >= 2 {
        let first_num = extract_chapter_number(&raw_items[0].0);
        let last_num = extract_chapter_number(&raw_items[raw_items.len() - 1].0);
        if let (Some(a), Some(b)) = (first_num, last_num) {
            if a > b {
                raw_items.reverse();
            }
        }
    }

    let chapters = raw_items
        .into_iter()
        .enumerate()
        .map(|(i, (title, url))| TocChapterItem {
            index: i + 1,
            title,
            url,
        })
        .collect::<Vec<_>>();

    let warning = if chapters.is_empty() {
        Some("ဒီ Link မှာ အခန်းစာရင်း (TOC) မတွေ့ပါ။ တချို့ site တွေက JavaScript/Login နဲ့ ဖွင့်ထားလို့ Browser Extension (WebToEpub) နဲ့ EPUB ထုတ်ပြီး သွင်းတာက ပိုအဆင်ပြေပါမယ်။".to_string())
    } else {
        None
    };

    TocScanResult {
        book_title,
        chapters,
        warning,
    }
}

pub async fn scan_book_toc(url: &str) -> Result<TocScanResult, String> {
    let trimmed_url = url.trim();
    if !trimmed_url.starts_with("http://") && !trimmed_url.starts_with("https://") {
        return Err("URL သည် http:// သို့မဟုတ် https:// ဖြင့် စရပါမည်။".to_string());
    }

    let client = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        .timeout(std::time::Duration::from_secs(25))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let response = client
        .get(trimmed_url)
        .send()
        .await
        .map_err(|e| format!("Link ကို ဖတ်၍မရပါ: {e}"))?;

    let status = response.status().as_u16();
    let html = response
        .text()
        .await
        .map_err(|e| format!("Response body ဖတ်၍မရပါ: {e}"))?;

    if looks_like_bot_challenge(status, &html) {
        return Err(
            "ဒီ Website မှာ Bot-check (Cloudflare) ခံထားလို့ Software ကနေ တိုက်ရိုက်ဆွဲမရပါ။ Browser Extension (WebToEpub) နဲ့ EPUB ထုတ်ပြီး 'EPUB' ခလုတ်နဲ့ သွင်းပေးပါဗျ။"
                .to_string(),
        );
    }
    if !(200..300).contains(&status) {
        return Err(format!("Server returned HTTP {status}"));
    }

    Ok(parse_toc_from_html(trimmed_url, &html))
}

pub async fn import_from_url(
    db: &Database,
    book_id: &str,
    url: &str,
    custom_title: Option<String>,
) -> Result<ImportResult, String> {
    let trimmed_url = url.trim();
    if !trimmed_url.starts_with("http://") && !trimmed_url.starts_with("https://") {
        return Err("URL must start with http:// or https://".to_string());
    }
    let settings = db.get_settings()?;
    let client = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let response = client
        .get(trimmed_url)
        .send()
        .await
        .map_err(|e| format!("Failed to fetch URL: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("Server returned HTTP {}", response.status()));
    }
    let html = response
        .text()
        .await
        .map_err(|e| format!("Failed to read response body: {e}"))?;

    let (detected_title, cleaned) = extract_text_from_html(&html, &settings.custom_junk_patterns);
    if cleaned.text.trim().is_empty() {
        return Err("No readable chapter text found on this page.".to_string());
    }
    let chapter_no = db.next_chapter_no(book_id)?;
    let title = custom_title
        .filter(|s| !s.trim().is_empty())
        .or(detected_title)
        .unwrap_or_else(|| format!("Chapter {chapter_no}"));

    db.insert_chapter(book_id, chapter_no, &title, &cleaned.text, trimmed_url)?;
    Ok(ImportResult {
        imported_count: 1,
        skipped_count: 0,
        cleaned_junk_lines: cleaned.removed_lines,
    })
}

pub fn import_raw_text(
    db: &Database,
    book_id: &str,
    title: &str,
    raw_text: &str,
) -> Result<ImportResult, String> {
    let settings = db.get_settings()?;
    let cleaned = clean_text(raw_text, &settings.custom_junk_patterns);
    if cleaned.text.trim().is_empty() {
        return Err("Chapter text is empty after cleaning.".to_string());
    }
    let chapter_no = db.next_chapter_no(book_id)?;
    let chapter_title = if title.trim().is_empty() {
        format!("Chapter {chapter_no}")
    } else {
        title.trim().to_string()
    };
    db.insert_chapter(book_id, chapter_no, &chapter_title, &cleaned.text, "")?;
    Ok(ImportResult {
        imported_count: 1,
        skipped_count: 0,
        cleaned_junk_lines: cleaned.removed_lines,
    })
}

fn read_zip_string(archive: &mut ZipArchive<File>, entry_name: &str) -> Result<String, String> {
    let mut file = archive
        .by_name(entry_name)
        .map_err(|e| format!("Missing EPUB entry '{entry_name}': {e}"))?;
    let mut content = String::new();
    file.read_to_string(&mut content)
        .map_err(|e| format!("Failed reading EPUB entry '{entry_name}': {e}"))?;
    Ok(content)
}

fn resolve_epub_path(base_dir: &str, href: &str) -> String {
    let clean_href = href.split('#').next().unwrap_or(href).split('?').next().unwrap_or(href);
    let joined = if base_dir.is_empty() {
        PathBuf::from(clean_href)
    } else {
        Path::new(base_dir).join(clean_href)
    };
    let mut parts: Vec<String> = Vec::new();
    for comp in joined.components() {
        match comp {
            std::path::Component::Normal(s) => parts.push(s.to_string_lossy().to_string()),
            std::path::Component::ParentDir => {
                parts.pop();
            }
            _ => {}
        }
    }
    parts.join("/")
}

pub fn import_epub_file(db: &Database, book_id: &str, epub_path: &str) -> Result<ImportResult, String> {
    let settings = db.get_settings()?;
    let file = File::open(epub_path).map_err(|e| format!("Cannot open EPUB file: {e}"))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("Invalid EPUB ZIP archive: {e}"))?;

    let container_xml = read_zip_string(&mut archive, "META-INF/container.xml")?;
    let container_doc =
        Document::parse(&container_xml).map_err(|e| format!("Invalid container.xml: {e}"))?;
    let opf_path = container_doc
        .descendants()
        .find(|n| n.has_tag_name("rootfile"))
        .and_then(|n| n.attribute("full-path"))
        .ok_or_else(|| "Could not find OPF rootfile in container.xml".to_string())?
        .to_string();

    let opf_dir = Path::new(&opf_path)
        .parent()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();

    let opf_xml = read_zip_string(&mut archive, &opf_path)?;
    let opf_doc = Document::parse(&opf_xml).map_err(|e| format!("Invalid OPF package document: {e}"))?;

    let mut manifest: HashMap<String, (String, String)> = HashMap::new();
    for node in opf_doc.descendants().filter(|n| n.has_tag_name("item")) {
        if let (Some(id), Some(href)) = (node.attribute("id"), node.attribute("href")) {
            let media_type = node.attribute("media-type").unwrap_or("").to_string();
            manifest.insert(id.to_string(), (href.to_string(), media_type));
        }
    }

    let spine_ids: Vec<String> = opf_doc
        .descendants()
        .filter(|n| n.has_tag_name("itemref"))
        .filter_map(|n| n.attribute("idref").map(ToString::to_string))
        .collect();

    if spine_ids.is_empty() {
        return Err("EPUB spine contains no readable chapters.".to_string());
    }

    let mut next_no = db.next_chapter_no(book_id)?;
    let mut imported_count = 0usize;
    let mut skipped_count = 0usize;
    let mut cleaned_junk_lines = 0usize;

    for idref in spine_ids {
        let Some((href, media_type)) = manifest.get(&idref) else {
            skipped_count += 1;
            continue;
        };
        if !media_type.contains("html") && !href.ends_with(".xhtml") && !href.ends_with(".html") && !href.ends_with(".htm") {
            skipped_count += 1;
            continue;
        }
        let full_entry = resolve_epub_path(&opf_dir, href);
        let Ok(xhtml) = read_zip_string(&mut archive, &full_entry) else {
            skipped_count += 1;
            continue;
        };
        let (detected_title, cleaned) = extract_text_from_html(&xhtml, &settings.custom_junk_patterns);
        cleaned_junk_lines += cleaned.removed_lines;
        if cleaned.text.trim().chars().count() < 30 {
            skipped_count += 1;
            continue;
        }
        let title = detected_title.unwrap_or_else(|| format!("Chapter {next_no}"));
        db.insert_chapter(book_id, next_no, &title, &cleaned.text, &full_entry)?;
        next_no += 1;
        imported_count += 1;
    }

    Ok(ImportResult {
        imported_count,
        skipped_count,
        cleaned_junk_lines,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_normalizes_reverse_toc_links() {
        let html = r#"
        <html><head><title>Test Novel</title></head><body>
          <h1>Extra's Survival</h1>
          <ul class="wp-manga-chapter">
            <li><a href="/novel/extra/chapter-3">Chapter 3: Awakening</a></li>
            <li><a href="/novel/extra/chapter-2">Chapter 2: First Trial</a></li>
            <li><a href="/novel/extra/chapter-1">Chapter 1: Prologue</a></li>
          </ul>
        </body></html>
        "#;
        let res = parse_toc_from_html("https://example.com/novel/extra/", html);
        assert_eq!(res.book_title.as_deref(), Some("Extra's Survival"));
        assert_eq!(res.chapters.len(), 3);
        assert_eq!(res.chapters[0].title, "Chapter 1: Prologue");
        assert_eq!(res.chapters[0].url, "https://example.com/novel/extra/chapter-1");
        assert_eq!(res.chapters[2].title, "Chapter 3: Awakening");
    }
}

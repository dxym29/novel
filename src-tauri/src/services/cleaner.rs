use regex::Regex;
use scraper::{ElementRef, Html, Node, Selector};
use std::sync::OnceLock;

#[derive(Debug, Clone)]
pub struct CleanOutcome {
    pub text: String,
    pub removed_lines: usize,
}

fn builtin_junk_patterns() -> &'static [Regex] {
    static PATTERNS: OnceLock<Vec<Regex>> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        [
            r"(?i)read\s+(?:more|latest|new|full)\s+(?:chapters?|novels?)?\s*(?:at|on)\b",
            r"(?i)this\s+chapter\s+(?:is|was)\s+(?:uploaded|hosted|stolen|translated)\s+(?:by|at|on)\b",
            r"(?i)visit\s+(?:https?://)?[a-z0-9.-]+\.[a-z]{2,}\b",
            r"(?i)(?:support|join|follow)\s+(?:us|our|the\s+translator|the\s+author)\b.*(?:patreon|ko-?fi|paypal|discord)\b",
            r"(?i)please\s+(?:vote|bookmark|comment|share|subscribe|follow)\b",
            r"(?i)if\s+you\s+find\s+any\s+errors\s*\(?broken\s+links",
            r"(?i)report\s+chapter|comment\s+section|previous\s+chapter|next\s+chapter|table\s+of\s+contents",
            r"(?i)(?:novelbin|novelfull|lightnovelpub|readlightnovel|boxnovel|wuxiaworld|webnovel\.com|69shuba|biquge|ranobes|freewebnovel|allnovel|novelbaba)\b",
            r"(?i)https?://\S+",
            r"^\s*(?:advertisement|sponsored|ads?)\s*$",
            r"请记住本书首发域名|最新章节|顶点小说|笔趣阁|手机用户请浏览|天才一秒记住",
        ]
        .iter()
        .filter_map(|p| Regex::new(p).ok())
        .collect()
    })
}

fn is_hidden_or_ad_element(el: ElementRef<'_>) -> bool {
    let name = el.value().name().to_ascii_lowercase();
    if matches!(
        name.as_str(),
        "script" | "style" | "noscript" | "iframe" | "ins" | "nav" | "header" | "footer" | "aside" | "form" | "button" | "svg"
    ) {
        return true;
    }
    if let Some(style) = el.value().attr("style") {
        let s = style.to_ascii_lowercase().replace(' ', "");
        if s.contains("display:none")
            || s.contains("visibility:hidden")
            || s.contains("opacity:0")
            || s.contains("font-size:0")
            || s.contains("height:0")
        {
            return true;
        }
    }
    let class_id = format!(
        "{} {}",
        el.value().attr("class").unwrap_or(""),
        el.value().attr("id").unwrap_or("")
    )
    .to_ascii_lowercase();
    for marker in [
        "ads",
        "ad-",
        "-ad",
        "advert",
        "sponsor",
        "promo",
        "banner",
        "watermark",
        "piracy",
        "notice",
        "chapter-nav",
        "nav-links",
        "social-share",
        "comments",
        "disqus",
    ] {
        if class_id.contains(marker) {
            return true;
        }
    }
    false
}

fn collect_clean_blocks(node: ElementRef<'_>, out: &mut Vec<String>) {
    if is_hidden_or_ad_element(node) {
        return;
    }
    let tag = node.value().name().to_ascii_lowercase();
    if matches!(tag.as_str(), "p" | "h1" | "h2" | "h3" | "h4" | "blockquote" | "li") {
        let mut buf = String::new();
        collect_inline_text(node, &mut buf);
        let trimmed = normalize_spaces(&buf);
        if !trimmed.is_empty() {
            out.push(trimmed);
        }
        return;
    }
    let mut had_block_child = false;
    for child in node.children() {
        if let Some(child_el) = ElementRef::wrap(child) {
            let child_tag = child_el.value().name().to_ascii_lowercase();
            if matches!(
                child_tag.as_str(),
                "p" | "div" | "section" | "article" | "h1" | "h2" | "h3" | "h4" | "blockquote" | "ul" | "ol" | "li"
            ) {
                had_block_child = true;
                collect_clean_blocks(child_el, out);
            }
        }
    }
    if !had_block_child {
        let mut buf = String::new();
        collect_inline_text(node, &mut buf);
        for line in buf.lines() {
            let trimmed = normalize_spaces(line);
            if !trimmed.is_empty() {
                out.push(trimmed);
            }
        }
    }
}

fn collect_inline_text(node: ElementRef<'_>, buf: &mut String) {
    if is_hidden_or_ad_element(node) {
        return;
    }
    for child in node.children() {
        match child.value() {
            Node::Text(t) => buf.push_str(t),
            Node::Element(el) => {
                if el.name().eq_ignore_ascii_case("br") {
                    buf.push('\n');
                } else if let Some(child_el) = ElementRef::wrap(child) {
                    collect_inline_text(child_el, buf);
                }
            }
            _ => {}
        }
    }
}

fn normalize_spaces(input: &str) -> String {
    input
        .replace(['\u{200B}', '\u{200C}', '\u{200D}', '\u{FEFF}', '\u{00A0}'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn extract_text_from_html(html: &str, custom_patterns: &[String]) -> (Option<String>, CleanOutcome) {
    let document = Html::parse_document(html);
    let title = Selector::parse("h1, h2.chapter-title, .chr-title, title")
        .ok()
        .and_then(|sel| {
            document
                .select(&sel)
                .map(|el| normalize_spaces(&el.text().collect::<String>()))
                .find(|t| !t.is_empty())
        });

    let content_selectors = [
        "#chapter-content",
        "#chr-content",
        ".chapter-content",
        ".chapter-c",
        ".reading-content",
        ".text-left",
        ".entry-content",
        ".post-content",
        "article",
        "main",
        "body",
    ];

    let mut blocks = Vec::new();
    for sel_str in content_selectors {
        if let Ok(sel) = Selector::parse(sel_str) {
            if let Some(root) = document.select(&sel).next() {
                collect_clean_blocks(root, &mut blocks);
                if blocks.iter().map(|b| b.len()).sum::<usize>() > 120 {
                    break;
                }
                blocks.clear();
            }
        }
    }

    let raw = blocks.join("\n\n");
    (title, clean_text(&raw, custom_patterns))
}

pub fn clean_text(raw: &str, custom_patterns: &[String]) -> CleanOutcome {
    let compiled_custom: Vec<Regex> = custom_patterns
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .filter_map(|s| Regex::new(&format!("(?i){}", regex::escape(s))).ok())
        .collect();

    let mut kept = Vec::new();
    let mut removed_lines = 0usize;

    for paragraph in raw.lines() {
        let line = normalize_spaces(paragraph);
        if line.is_empty() {
            continue;
        }
        let is_builtin_junk = builtin_junk_patterns().iter().any(|re| re.is_match(&line));
        let is_custom_junk = compiled_custom.iter().any(|re| re.is_match(&line));
        if is_builtin_junk || is_custom_junk {
            removed_lines += 1;
            continue;
        }
        kept.push(line);
    }

    CleanOutcome {
        text: kept.join("\n\n"),
        removed_lines,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_webnovel_ads_and_custom_junk() {
        let raw = "Chapter 1\nRead latest chapters at novelbin.com\nHe drew his sword.\nJoin our Patreon for 10 advance chapters!\nMyCustomWatermarkLine";
        let out = clean_text(raw, &["MyCustomWatermarkLine".to_string()]);
        assert_eq!(out.removed_lines, 3);
        assert!(out.text.contains("He drew his sword."));
        assert!(!out.text.contains("novelbin"));
        assert!(!out.text.contains("Patreon"));
        assert!(!out.text.contains("MyCustomWatermarkLine"));
    }
}

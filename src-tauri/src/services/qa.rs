use crate::domain::models::{QaIssue, QaReport};
use regex::Regex;
use std::collections::HashSet;
use std::sync::OnceLock;

fn english_word_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b[A-Za-z]{2,}\b").expect("valid english regex"))
}

fn cjk_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"[\p{Han}\p{Hiragana}\p{Katakana}\p{Hangul}]+").expect("valid cjk regex"))
}

pub fn scan_translation(text: &str, allowlist: &[String]) -> QaReport {
    if text.trim().is_empty() {
        return QaReport::default();
    }
    let allowed: HashSet<String> = allowlist
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();

    let mut english_count = 0usize;
    let mut cjk_count = 0usize;
    let mut issues = Vec::new();

    for (idx, line) in text.lines().enumerate() {
        let line_no = idx + 1;
        for m in english_word_regex().find_iter(line) {
            let word = m.as_str();
            if allowed.contains(&word.to_ascii_lowercase()) {
                continue;
            }
            english_count += 1;
            if issues.len() < 40 {
                issues.push(QaIssue {
                    kind: "english".to_string(),
                    token: word.to_string(),
                    line: line_no,
                });
            }
        }
        for m in cjk_regex().find_iter(line) {
            cjk_count += 1;
            if issues.len() < 40 {
                issues.push(QaIssue {
                    kind: "cjk".to_string(),
                    token: m.as_str().to_string(),
                    line: line_no,
                });
            }
        }
    }

    QaReport {
        english_count,
        cjk_count,
        issues,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_english_and_cjk_while_respecting_allowlist() {
        let text = "သူ့ရဲ့ HP ၁၀၀ ကျန်သေးတယ်။\nSystem က notification ပို့လိုက်ပြီး 修炼 စတင်သည်။";
        let report = scan_translation(text, &["HP".to_string(), "MP".to_string()]);
        assert_eq!(report.english_count, 2);
        assert_eq!(report.cjk_count, 1);
        assert_eq!(report.issues.len(), 3);
    }
}

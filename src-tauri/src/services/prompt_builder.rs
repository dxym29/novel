use crate::domain::models::{BuiltPrompt, GlossaryTerm};
use crate::storage::db::Database;

pub fn build_translation_prompt(db: &Database, chapter_id: &str) -> Result<BuiltPrompt, String> {
    let settings = db.get_settings()?;
    let chapter = db.get_chapter(chapter_id)?;
    let book = db.get_book(&chapter.book_id)?;
    let all_profiles = db.list_style_profiles()?;
    let all_glossary = db.list_glossary(&book.id)?;
    let prev_tail = db.get_previous_chapter_tail(&book.id, chapter.chapter_no)?;

    let selected_profiles: Vec<_> = all_profiles
        .into_iter()
        .filter(|p| book.style_profile_ids.contains(&p.id))
        .collect();

    // Smart Relevant-Only Glossary Filter: include only terms that appear in this chapter's source text.
    let source_lower = chapter.source_text.to_lowercase();
    let matched_glossary: Vec<&GlossaryTerm> = all_glossary
        .iter()
        .filter(|term| {
            let needle = term.original.trim();
            !needle.is_empty() && source_lower.contains(&needle.to_lowercase())
        })
        .collect();

    let mut allowlist = settings.default_allowlist.clone();
    allowlist.extend(book.allowlist.clone());
    allowlist.sort();
    allowlist.dedup();

    let mut sections: Vec<String> = Vec::new();

    sections.push(format!(
        "=== SYSTEM / GLOBAL TRANSLATION RULES ===\n{}\nAllowed non-Burmese tokens (only these may remain in Latin script): {}",
        settings.global_rules.trim(),
        if allowlist.is_empty() { "None".to_string() } else { allowlist.join(", ") }
    ));

    let mut matched_sample_count = 0usize;
    if !selected_profiles.is_empty() {
        let mut style_block = String::from("=== GENRE & STYLE PROFILES ===");
        for profile in &selected_profiles {
            style_block.push_str(&format!("\n\n[Style: {}]", profile.name));
            if !profile.rules.trim().is_empty() {
                style_block.push_str(&format!("\nRules: {}", profile.rules.trim()));
            }
            if !profile.pronoun_guide.trim().is_empty() {
                style_block.push_str(&format!("\nPronoun & Voice Guide: {}", profile.pronoun_guide.trim()));
            }
            for sample in profile.samples.iter().take(2) {
                matched_sample_count += 1;
                style_block.push_str(&format!(
                    "\n\n--- Style Reference Sample #{matched_sample_count} ---\nSource:\n{}\nTarget (Follow this exact Burmese writing style):\n{}",
                    sample.source_excerpt.trim(),
                    sample.translated_excerpt.trim()
                ));
            }
        }
        sections.push(style_block);
    }

    if !book.custom_rules.trim().is_empty() || !book.rolling_summary.trim().is_empty() {
        let mut book_block = format!("=== BOOK CONTEXT: {} ===", book.title);
        if !book.custom_rules.trim().is_empty() {
            book_block.push_str(&format!("\nBook-Specific Instructions:\n{}", book.custom_rules.trim()));
        }
        if !book.rolling_summary.trim().is_empty() {
            book_block.push_str(&format!("\nStory Summary So Far:\n{}", book.rolling_summary.trim()));
        }
        sections.push(book_block);
    }

    if !matched_glossary.is_empty() {
        let mut g_block = format!(
            "=== CHAPTER GLOSSARY ({} matched out of {} book terms — MUST FOLLOW EXACTLY) ===",
            matched_glossary.len(),
            all_glossary.len()
        );
        for term in &matched_glossary {
            let mut details = Vec::new();
            if !term.gender.is_empty() {
                details.push(format!("gender: {}", term.gender));
            }
            if !term.pronoun_self.is_empty() {
                details.push(format!("self: {}", term.pronoun_self));
            }
            if !term.pronoun_other.is_empty() {
                details.push(format!("to-others: {}", term.pronoun_other));
            }
            if !term.voice.is_empty() {
                details.push(format!("voice: {}", term.voice));
            }
            if !term.note.is_empty() {
                details.push(term.note.clone());
            }
            let suffix = if details.is_empty() {
                String::new()
            } else {
                format!(" ({})", details.join("; "))
            };
            g_block.push_str(&format!(
                "\n- [{}] {} => {}{}",
                term.category, term.original, term.translation, suffix
            ));
        }
        sections.push(g_block);
    }

    if let Some(tail) = prev_tail {
        if !tail.trim().is_empty() {
            sections.push(format!(
                "=== PREVIOUS CHAPTER ENDING (For Continuity Only — Do Not Re-translate) ===\n{}",
                tail.trim()
            ));
        }
    }

    sections.push(format!(
        "=== SOURCE CHAPTER TO TRANSLATE ===\nChapter {}: {}\n\n{}\n\n=== OUTPUT REQUIREMENT ===\nOutput ONLY the natural Burmese translation of the source chapter above. Do not include commentary or English notes.",
        chapter.chapter_no,
        chapter.title,
        chapter.source_text.trim()
    ));

    let prompt = sections.join("\n\n");
    let estimated_chars = prompt.chars().count();

    Ok(BuiltPrompt {
        prompt,
        matched_glossary_count: matched_glossary.len(),
        total_glossary_count: all_glossary.len(),
        matched_sample_count,
        estimated_chars,
    })
}

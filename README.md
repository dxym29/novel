# Novel Translator Studio

A desktop studio app built with **Tauri v2 + React + Rust** for translating web novels and EPUB books into natural Burmese with consistent character names, pronouns, writing style, and story continuity.

---

## Features

- **Multi-Source Chapter Import & Ad Cleaning**
  - **TOC Scanner:** Paste a novel's table-of-contents URL to scan and select chapters (automatically filters out CTA buttons like `READ NOW` and misplaced `Latest Chapter` banner links).
  - **URL Pattern Batch Import:** Pull chapter ranges using `{n}` templates (e.g. `https://example.com/novel/chapter-{n}`).
  - **EPUB & Raw Text Import:** Import `.epub` files or paste raw chapter text with automatic junk/ad-line removal (`Add Junk` custom filter).
- **3-Layer Context-Aware Translation**
  - **Global Rules & Allowlist:** Enforce Burmese-only output while allowing specific tokens (`HP`, `MP`, `XP`, `Lv`, etc.).
  - **Genre & Style Profiles:** Reusable tone/pronoun guides plus **`Save Style`** reference samples so every chapter matches your preferred Burmese prose.
  - **Smart Relevant Glossary + Rolling Story Summary:** Automatically injects only the glossary terms that appear in the current chapter along with the story summary so far and the previous chapter's ending for continuity.
- **Batch Translate Queue**
  - Translate chapter ranges sequentially with **Pause / Resume / Stop** and **Skip Already Translated**.
  - **Auto Glossary & Summary:** Extracts new characters/terms and updates the book's rolling summary after each chapter so the next chapter uses them immediately.
  - **Auto QA Fix:** Detects leftover English/CJK tokens and automatically re-translates affected paragraphs.
- **Flexible AI Engine**
  - Works with local AI CLIs (Antigravity `agy` CLI, Gemini CLI, etc.) or direct API endpoints.
  - **`Copy Prompt`** button to copy the complete 3-layer prompt for manual use in external AI chats (Gemini, ChatGPT, Claude, etc.).
- **Workspace & Export Tools**
  - Chapter sidebar with **All / Remaining (Draft) / Done** filter tabs and quick search.
  - **Find & Replace All** across all translated chapters in a book.
  - **Export `.xlsx`** (chapters + glossary) and **SQLite Backup / Restore**.

---

## Tech Stack

- **Frontend:** React 19, TypeScript, Vite, Lucide Icons
- **Backend / Desktop:** Tauri v2, Rust (`rusqlite`, `reqwest`, `scraper`, `zip`, `roxmltree`)
- **Storage:** Local SQLite (`studio.db` in app data directory)

---

## Prerequisites

- [Node.js](https://nodejs.org/) (v18+)
- [Rust & Cargo](https://www.rust-lang.org/tools/install)
- Windows WebView2 Runtime (pre-installed on Windows 10/11)

---

## Getting Started

```bash
# 1. Install frontend dependencies
npm install

# 2. Run in development mode
npm run tauri dev

# 3. Build production desktop installers (.exe / .msi)
npm run tauri build
```

Built installers will be generated in `src-tauri/target/release/bundle/`.

---

## Project Structure

```text
novel-translator-studio/
├── src/
│   ├── components/
│   │   ├── BookWorkspace.tsx      # Chapter editor, TOC/URL/EPUB import, Batch Translate, Glossary
│   │   ├── StyleProfilesView.tsx  # Genre style profiles & reference samples
│   │   ├── AiSettingsView.tsx     # CLI / API provider & model settings
│   │   └── GlobalSettingsView.tsx # Global translation rules, junk filters, DB backup/restore
│   ├── lib/api.ts                 # Tauri IPC wrappers
│   └── types/studio.ts            # TypeScript models
└── src-tauri/
    └── src/
        ├── commands/mod.rs        # Tauri command handlers
        ├── services/
        │   ├── ai_engine.rs       # AI CLI & API translation, QA fix, glossary extraction
        │   ├── prompt_builder.rs  # 3-layer prompt assembly
        │   ├── importer.rs        # TOC scraper, URL/EPUB/Text importers
        │   ├── cleaner.rs         # HTML extraction & ad/junk cleaner
        │   ├── qa.rs              # English/CJK leftover detector
        │   └── exporter.rs        # Excel (.xlsx) exporter
        └── storage/db.rs          # SQLite schema & queries
```

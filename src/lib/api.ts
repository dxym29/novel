import { invoke } from '@tauri-apps/api/core'
import { open, save } from '@tauri-apps/plugin-dialog'
import type {
  AiConfig,
  AppSettings,
  Book,
  BuiltPrompt,
  Chapter,
  ChapterSummary,
  CliCheckResult,
  CliProviderStatus,
  ExportResult,
  GlossaryExtractResult,
  GlossaryTerm,
  ImportResult,
  ModelOption,
  QaFixResult,
  ReplaceResult,
  StyleProfile,
  StyleSample,
  TocScanResult,
  TranslateResult,
} from '../types/studio'

export const api = {
  getSettings: () => invoke<AppSettings>('get_settings'),
  updateSettings: (settings: AppSettings) => invoke<AppSettings>('update_settings', { settings }),
  addJunkPattern: (pattern: string) => invoke<AppSettings>('add_junk_pattern', { pattern }),

  listStyleProfiles: () => invoke<StyleProfile[]>('list_style_profiles'),
  saveStyleProfile: (payload: {
    id: string | null
    name: string
    tags: string[]
    rules: string
    pronounGuide: string
  }) => invoke<StyleProfile>('save_style_profile', payload),
  deleteStyleProfile: (id: string) => invoke<void>('delete_style_profile', { id }),
  addStyleSample: (payload: {
    profileId: string
    sourceExcerpt: string
    translatedExcerpt: string
    note: string
  }) => invoke<StyleSample>('add_style_sample', payload),
  deleteStyleSample: (id: string) => invoke<void>('delete_style_sample', { id }),

  listBooks: () => invoke<Book[]>('list_books'),
  saveBook: (payload: {
    id: string | null
    title: string
    originalTitle: string
    author: string
    sourceType: string
    sourceUrl: string
    styleProfileIds: string[]
    customRules: string
    allowlist: string[]
    rollingSummary: string
  }) => invoke<Book>('save_book', payload),
  deleteBook: (id: string) => invoke<void>('delete_book', { id }),

  listChapters: (bookId: string) => invoke<ChapterSummary[]>('list_chapters', { bookId }),
  getChapter: (chapterId: string) => invoke<Chapter>('get_chapter', { chapterId }),
  updateChapter: (payload: {
    chapterId: string
    title: string
    sourceText: string
    translatedText: string
    status: string
  }) => invoke<Chapter>('update_chapter', payload),
  recleanChapterSource: (chapterId: string) => invoke<[Chapter, number]>('reclean_chapter_source', { chapterId }),
  deleteChapter: (chapterId: string) => invoke<void>('delete_chapter', { chapterId }),

  importChapterUrl: (bookId: string, url: string, customTitle?: string) =>
    invoke<ImportResult>('import_chapter_url', { bookId, url, customTitle: customTitle || null }),
  scanBookToc: (url: string) => invoke<TocScanResult>('scan_book_toc_cmd', { url }),
  importChapterText: (bookId: string, title: string, rawText: string) =>
    invoke<ImportResult>('import_chapter_text', { bookId, title, rawText }),
  pickAndImportEpub: async (bookId: string): Promise<ImportResult | null> => {
    const selected = await open({
      multiple: false,
      filters: [{ name: 'EPUB Books', extensions: ['epub'] }],
    })
    if (typeof selected !== 'string') return null
    return invoke<ImportResult>('import_book_epub', { bookId, epubPath: selected })
  },

  listGlossary: (bookId: string) => invoke<GlossaryTerm[]>('list_glossary', { bookId }),
  saveGlossaryTerm: (term: GlossaryTerm) => invoke<GlossaryTerm>('save_glossary_term', { term }),
  deleteGlossaryTerm: (id: string) => invoke<void>('delete_glossary_term', { id }),

  buildChapterPrompt: (chapterId: string) => invoke<BuiltPrompt>('build_chapter_prompt', { chapterId }),

  getAiConfig: () => invoke<AiConfig>('get_ai_config'),
  updateAiConfig: (config: AiConfig) => invoke<AiConfig>('update_ai_config', { config }),
  listAiCliProviders: () => invoke<CliProviderStatus[]>('list_ai_cli_providers'),
  listAiModels: (opts?: { providerKind?: string; cliProvider?: string; apiProtocol?: string }) =>
    invoke<ModelOption[]>('list_ai_models', {
      providerKind: opts?.providerKind ?? null,
      cliProvider: opts?.cliProvider ?? null,
      apiProtocol: opts?.apiProtocol ?? null,
    }),
  checkAiCliProvider: (providerId: string) => invoke<CliCheckResult>('check_ai_cli_provider', { providerId }),
  runChapterTranslation: (chapterId: string) => invoke<TranslateResult>('run_chapter_translation', { chapterId }),
  runChapterQaFix: (chapterId: string) => invoke<QaFixResult>('run_chapter_qa_fix', { chapterId }),
  extractChapterGlossary: (chapterId: string, updateSummary = true) =>
    invoke<GlossaryExtractResult>('extract_chapter_glossary', { chapterId, updateSummary }),
  prescanBookGlossary: (bookId: string, maxChapters = 5) =>
    invoke<GlossaryExtractResult>('prescan_book_glossary', { bookId, maxChapters }),
  approveGlossaryTerm: (id: string) => invoke<void>('approve_glossary_term', { id }),
  approveAllGlossary: (bookId: string) => invoke<number>('approve_all_glossary', { bookId }),
  replaceInBookChapters: (bookId: string, findText: string, replaceText: string) =>
    invoke<ReplaceResult>('replace_in_book_chapters', { bookId, findText, replaceText }),
  pickAndExportBookXlsx: async (bookId: string, defaultName: string): Promise<ExportResult | null> => {
    const dest = await save({
      defaultPath: `${defaultName}.xlsx`,
      filters: [{ name: 'MM Novel Excel Workbook', extensions: ['xlsx'] }],
    })
    if (!dest) return null
    return invoke<ExportResult>('export_book_xlsx', { bookId, destPath: dest })
  },
  pickAndBackupDb: async (): Promise<string | null> => {
    const dest = await save({
      defaultPath: 'novel-translator-studio-backup.db',
      filters: [{ name: 'SQLite Database', extensions: ['db'] }],
    })
    if (!dest) return null
    await invoke<void>('backup_sqlite_db', { destPath: dest })
    return dest
  },
  pickAndRestoreDb: async (): Promise<string | null> => {
    const selected = await open({
      multiple: false,
      filters: [{ name: 'SQLite Database', extensions: ['db'] }],
    })
    if (typeof selected !== 'string') return null
    await invoke<void>('restore_sqlite_db', { sourcePath: selected })
    return selected
  },
}

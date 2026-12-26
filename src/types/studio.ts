export interface AppSettings {
  globalRules: string
  defaultAllowlist: string[]
  customJunkPatterns: string[]
}

export interface StyleSample {
  id: string
  profileId: string
  sourceExcerpt: string
  translatedExcerpt: string
  note: string
  createdAt: string
}

export interface StyleProfile {
  id: string
  name: string
  tags: string[]
  rules: string
  pronounGuide: string
  samples: StyleSample[]
  updatedAt: string
}

export interface Book {
  id: string
  title: string
  originalTitle: string
  author: string
  sourceType: string
  sourceUrl: string
  styleProfileIds: string[]
  customRules: string
  allowlist: string[]
  rollingSummary: string
  chapterCount: number
  translatedCount: number
  glossaryCount: number
  createdAt: string
  updatedAt: string
}

export interface ChapterSummary {
  id: string
  bookId: string
  chapterNo: number
  title: string
  status: string
  qaWarningCount: number
  updatedAt: string
}

export interface QaIssue {
  kind: 'english' | 'cjk' | string
  token: string
  line: number
}

export interface QaReport {
  englishCount: number
  cjkCount: number
  issues: QaIssue[]
}

export interface Chapter {
  id: string
  bookId: string
  chapterNo: number
  title: string
  sourceText: string
  translatedText: string
  status: string
  sourceUrl: string
  qaReport: QaReport
  updatedAt: string
}

export type GlossaryCategory =
  | 'characters'
  | 'cultivation_ranks'
  | 'skills'
  | 'locations'
  | 'organizations'
  | 'items'
  | 'other'

export interface GlossaryTerm {
  id: string
  bookId: string
  category: GlossaryCategory | string
  original: string
  translation: string
  gender: string
  pronounSelf: string
  pronounOther: string
  voice: string
  note: string
  sortOrder: number
  status?: 'approved' | 'auto' | string
}

export interface BuiltPrompt {
  prompt: string
  matchedGlossaryCount: number
  totalGlossaryCount: number
  matchedSampleCount: number
  estimatedChars: number
}

export interface ImportResult {
  importedCount: number
  skippedCount: number
  cleanedJunkLines: number
}

export interface AiConfig {
  providerKind: 'cli' | 'custom_api' | string
  cliProvider: 'claude_code' | 'codex' | 'agy' | 'qoder' | 'opencode' | string
  cliModel: string
  cliEffort: 'low' | 'medium' | 'high' | string
  apiProtocol: 'gemini' | 'openai_compatible' | 'anthropic' | string
  apiBaseUrl: string
  apiKey: string
  apiModel: string
}

export interface ModelOption {
  id: string
  label: string
  supportsEffort: boolean
}

export interface CliProviderStatus {
  id: string
  label: string
  binaries: string[]
  available: boolean
  binaryPath: string | null
}

export interface CliCheckResult {
  id: string
  available: boolean
  connected: boolean
  version: string
  message: string
}

export interface TranslateResult {
  chapter: Chapter
  matchedGlossaryCount: number
  matchedSampleCount: number
  providerLabel: string
}

export interface QaFixResult {
  chapter: Chapter
  fixedParagraphs: number
}

export interface GlossaryExtractResult {
  addedCount: number
  addedTerms: GlossaryTerm[]
  updatedSummary: string | null
}

export interface ReplaceResult {
  updatedChapters: number
  totalReplacements: number
}

export interface ExportResult {
  path: string
  chapterCount: number
  glossaryCount: number
}

export interface TocChapterItem {
  index: number
  title: string
  url: string
}

export interface TocScanResult {
  bookTitle: string | null
  chapters: TocChapterItem[]
  warning: string | null
}

export const GLOSSARY_CATEGORIES: { id: GlossaryCategory; label: string }[] = [
  { id: 'characters', label: 'ဇာတ်ကောင်များ (Characters)' },
  { id: 'cultivation_ranks', label: 'သိုင်း/ကျင့်ကြံမှုအဆင့် (Ranks)' },
  { id: 'skills', label: 'ပညာရပ်/လက်နက် (Skills)' },
  { id: 'locations', label: 'နေရာဒေသ (Locations)' },
  { id: 'organizations', label: 'ဂိုဏ်း/အဖွဲ့အစည်း (Sects)' },
  { id: 'items', label: 'ပစ္စည်း/ဆေးလုံး (Items)' },
  { id: 'other', label: 'အခြား (Other)' },
]

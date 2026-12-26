import { useEffect, useRef, useState } from 'react'
import {
  AlertTriangle,
  ArrowLeft,
  BookOpen,
  Check,
  CheckCheck,
  ClipboardCopy,
  Download,
  FileText,
  Filter,
  Globe,
  Languages,
  Layers,
  Pause,
  Play,
  Plus,
  RefreshCw,
  Replace,
  Save,
  ScanSearch,
  Search,
  Sparkles,
  Square,
  Trash2,
  Upload,
  Wand2,
} from 'lucide-react'
import { api } from '../lib/api'
import {
  GLOSSARY_CATEGORIES,
  type AiConfig,
  type Book,
  type Chapter,
  type ChapterSummary,
  type CliProviderStatus,
  type GlossaryCategory,
  type GlossaryTerm,
  type ModelOption,
  type StyleProfile,
  type TocChapterItem,
} from '../types/studio'

type Props = {
  book: Book
  profiles: StyleProfile[]
  onBack: () => void
  onNotify: (msg: string) => void
  onBookUpdated: () => void
}

export function BookWorkspace({ book, profiles, onBack, onNotify, onBookUpdated }: Props) {
  const [chapters, setChapters] = useState<ChapterSummary[]>([])
  const [activeChapter, setActiveChapter] = useState<Chapter | null>(null)
  const [title, setTitle] = useState('')
  const [sourceText, setSourceText] = useState('')
  const [translatedText, setTranslatedText] = useState('')
  const [status, setStatus] = useState('draft')
  const [saving, setSaving] = useState(false)
  const [translating, setTranslating] = useState(false)
  const [fixingQa, setFixingQa] = useState(false)
  const [prescanning, setPrescanning] = useState(false)
  const [aiConfig, setAiConfig] = useState<AiConfig | null>(null)
  const [aiModels, setAiModels] = useState<ModelOption[]>([])
  const [cliProviders, setCliProviders] = useState<CliProviderStatus[]>([])

  // Book TOC URL scanner state
  const [urlTab, setUrlTab] = useState<'toc' | 'direct'>('toc')
  const [tocScanning, setTocScanning] = useState(false)
  const [tocBookTitle, setTocBookTitle] = useState<string | null>(null)
  const [tocChapters, setTocChapters] = useState<TocChapterItem[]>([])
  const [tocWarning, setTocWarning] = useState<string | null>(null)
  const [tocSelected, setTocSelected] = useState<number[]>([])
  const [tocSearch, setTocSearch] = useState('')
  const [tocRangeFrom, setTocRangeFrom] = useState('1')
  const [tocRangeTo, setTocRangeTo] = useState('')
  const [tocImporting, setTocImporting] = useState(false)
  const [tocProgress, setTocProgress] = useState({ done: 0, total: 0, imported: 0, failed: 0, current: '' })
  const tocStopRef = useRef(false)

  // Batch translate queue state
  const [batchOpen, setBatchOpen] = useState(false)
  const [batchFrom, setBatchFrom] = useState('1')
  const [batchTo, setBatchTo] = useState('10')
  const [batchAutoGlossary, setBatchAutoGlossary] = useState(true)
  const [batchAutoQaFix, setBatchAutoQaFix] = useState(true)
  const [batchSkipTranslated, setBatchSkipTranslated] = useState(true)
  const [batchRunning, setBatchRunning] = useState(false)
  const [batchPaused, setBatchPaused] = useState(false)
  const [batchProgress, setBatchProgress] = useState<{ done: number; total: number; current: string }>({ done: 0, total: 0, current: '' })
  const [batchLogs, setBatchLogs] = useState<string[]>([])
  const batchStopRef = useRef(false)
  const batchPauseRef = useRef(false)

  // Find & Replace across all chapters
  const [replaceOpen, setReplaceOpen] = useState(false)
  const [findText, setFindText] = useState('')
  const [replaceText, setReplaceText] = useState('')

  // URL Range batch import
  const [urlRangeFrom, setUrlRangeFrom] = useState('')
  const [urlRangeTo, setUrlRangeTo] = useState('')

  const [glossary, setGlossary] = useState<GlossaryTerm[]>([])
  const [chapterFilter, setChapterFilter] = useState<'all' | 'draft' | 'done'>('all')
  const [chapterSearch, setChapterSearch] = useState('')

  const [gCategory, setGCategory] = useState<GlossaryCategory | 'all'>('all')
  const [newTermOpen, setNewTermOpen] = useState(false)
  const [termForm, setTermForm] = useState<GlossaryTerm>({
    id: '',
    bookId: book.id,
    category: 'characters',
    original: '',
    translation: '',
    gender: '',
    pronounSelf: '',
    pronounOther: '',
    voice: '',
    note: '',
    sortOrder: 0,
  })

  const [importMode, setImportMode] = useState<'url' | 'text' | null>(null)
  const [importUrl, setImportUrl] = useState('')
  const [importTitle, setImportTitle] = useState('')
  const [importText, setImportText] = useState('')
  const [importing, setImporting] = useState(false)

  async function refreshBookData(pickChapterId?: string) {
    const [chList, gList] = await Promise.all([api.listChapters(book.id), api.listGlossary(book.id)])
    setChapters(chList)
    setGlossary(gList)
    const targetId = pickChapterId ?? activeChapter?.id ?? chList[0]?.id
    if (targetId && chList.some(c => c.id === targetId)) {
      await openChapter(targetId)
    } else {
      setActiveChapter(null)
    }
  }

  async function loadAiPicker(overrideCfg?: AiConfig) {
    try {
      const [cfg, providers] = await Promise.all([
        overrideCfg ? Promise.resolve(overrideCfg) : api.getAiConfig(),
        api.listAiCliProviders(),
      ])
      setAiConfig(cfg)
      setCliProviders(providers)
      const list = await api.listAiModels({
        providerKind: cfg.providerKind,
        cliProvider: cfg.cliProvider,
        apiProtocol: cfg.apiProtocol,
      })
      setAiModels(list)
    } catch {
      /* Ignore if CLI unavailable */
    }
  }

  async function updateAiQuick(patch: Partial<AiConfig>) {
    if (!aiConfig) return
    const next = { ...aiConfig, ...patch }
    setAiConfig(next)
    await api.updateAiConfig(next)
    if (
      patch.providerKind !== undefined ||
      patch.cliProvider !== undefined ||
      patch.apiProtocol !== undefined
    ) {
      await loadAiPicker(next)
    }
  }

  function renderAiModelControls(showProvider = false) {
    if (!aiConfig) return null
    const availableClis = cliProviders.filter(p => p.available)
    const providerSelectValue =
      aiConfig.providerKind === 'custom_api' ? 'custom_api' : `cli:${aiConfig.cliProvider}`

    return (
      <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
        {showProvider && (
          <select
            aria-label="AI Provider"
            style={{ padding: '7px 9px', borderRadius: 8, border: '1px solid var(--border)', background: 'var(--bg)', fontSize: 12 }}
            value={providerSelectValue}
            disabled={translating || batchRunning}
            onChange={e => {
              const v = e.target.value
              if (v === 'custom_api') {
                void updateAiQuick({ providerKind: 'custom_api' })
              } else {
                const cliId = v.replace('cli:', '')
                void updateAiQuick({ providerKind: 'cli', cliProvider: cliId, cliModel: '' })
              }
            }}
          >
            {(availableClis.length > 0 ? availableClis : cliProviders).map(p => (
              <option key={p.id} value={`cli:${p.id}`}>
                {p.label}{p.available ? '' : ' (Not found)'}
              </option>
            ))}
            <option value="custom_api">Custom API ({aiConfig.apiProtocol})</option>
          </select>
        )}
        <select
          aria-label="AI Model"
          style={{ padding: '7px 9px', borderRadius: 8, border: '1px solid var(--border)', background: 'var(--bg)', fontSize: 12 }}
          value={aiConfig.providerKind === 'cli' ? aiConfig.cliModel : aiConfig.apiModel}
          disabled={translating || batchRunning}
          onChange={e =>
            void updateAiQuick(
              aiConfig.providerKind === 'cli' ? { cliModel: e.target.value } : { apiModel: e.target.value },
            )
          }
        >
          {aiConfig.providerKind === 'cli' && <option value="">Default ({aiConfig.cliProvider})</option>}
          {aiModels.map(m => (
            <option key={m.id} value={m.id}>{m.label}</option>
          ))}
        </select>
        {aiConfig.providerKind === 'cli' && (
          <select
            aria-label="Effort"
            style={{ padding: '7px 9px', borderRadius: 8, border: '1px solid var(--border)', background: 'var(--bg)', fontSize: 12 }}
            value={aiConfig.cliEffort || 'low'}
            disabled={translating || batchRunning}
            onChange={e => void updateAiQuick({ cliEffort: e.target.value })}
          >
            <option value="low">Low (Fast)</option>
            <option value="medium">Medium</option>
            <option value="high">High</option>
          </select>
        )}
        <button
          type="button"
          className="btn-secondary"
          style={{ padding: '0 8px', minHeight: 32 }}
          onClick={() => void loadAiPicker()}
          title="Refresh models"
        >
          <RefreshCw size={13} />
        </button>
      </div>
    )
  }

  async function runTocScan() {
    if (!importUrl.trim() || tocScanning) return
    setTocScanning(true)
    setTocWarning(null)
    setTocChapters([])
    setTocSelected([])
    setTocBookTitle(null)
    try {
      const res = await api.scanBookToc(importUrl.trim())
      setTocBookTitle(res.bookTitle)
      setTocChapters(res.chapters)
      setTocWarning(res.warning)
      setTocSelected(res.chapters.map(c => c.index))
      setTocRangeFrom('1')
      setTocRangeTo(res.chapters.length > 0 ? String(res.chapters.length) : '')
    } catch (e) {
      setTocWarning(String(e))
    } finally {
      setTocScanning(false)
    }
  }

  function applyTocRange() {
    const from = Math.max(1, Number(tocRangeFrom) || 1)
    const to = Math.min(tocChapters.length, Number(tocRangeTo) || tocChapters.length)
    if (to < from) return
    setTocSelected(tocChapters.filter(c => c.index >= from && c.index <= to).map(c => c.index))
  }

  function toggleTocIndex(idx: number) {
    setTocSelected(prev => (prev.includes(idx) ? prev.filter(x => x !== idx) : [...prev, idx]))
  }

  async function runTocImportSelected() {
    const selectedSet = new Set(tocSelected)
    const queue = tocChapters.filter(c => selectedSet.has(c.index))
    if (queue.length === 0) return onNotify('Import လုပ်ရန် အခန်းအနည်းဆုံး ၁ ခန်း ရွေးပါ။')

    setTocImporting(true)
    tocStopRef.current = false
    let imported = 0
    let failed = 0
    let cleaned = 0
    setTocProgress({ done: 0, total: queue.length, imported: 0, failed: 0, current: queue[0].title })

    for (let i = 0; i < queue.length; i++) {
      if (tocStopRef.current) break
      const item = queue[i]
      setTocProgress({ done: i, total: queue.length, imported, failed, current: `${item.index}. ${item.title}` })
      try {
        const res = await api.importChapterUrl(book.id, item.url, item.title)
        imported += res.importedCount
        cleaned += res.cleanedJunkLines
      } catch {
        failed += 1
      }
      setTocProgress({ done: i + 1, total: queue.length, imported, failed, current: `${item.index}. ${item.title}` })
    }

    setTocImporting(false)
    await refreshBookData()
    onBookUpdated()
    onNotify(
      `အခန်း ${imported} ခန်း ဆွဲပြီးပါပြီ${failed > 0 ? ` (မရသောအခန်း ${failed} ခန်း)` : ''} · ကြော်ငြာ ${cleaned} ကြောင်း ရှင်းထားသည်`,
    )
    if (!tocStopRef.current && imported > 0) {
      setImportMode(null)
    }
  }

  useEffect(() => {
    void refreshBookData()
    void loadAiPicker()
  }, [book.id])

  async function openChapter(chapterId: string) {
    const ch = await api.getChapter(chapterId)
    setActiveChapter(ch)
    setTitle(ch.title)
    setSourceText(ch.sourceText)
    setTranslatedText(ch.translatedText)
    setStatus(ch.status)
  }

  async function saveChapter() {
    if (!activeChapter) return
    setSaving(true)
    try {
      const updated = await api.updateChapter({
        chapterId: activeChapter.id,
        title,
        sourceText,
        translatedText,
        status,
      })
      setActiveChapter(updated)
      const chList = await api.listChapters(book.id)
      setChapters(chList)
      onBookUpdated()
      onNotify('အခန်း သိမ်းပြီးပါပြီ။')
    } catch (e) {
      onNotify(String(e))
    } finally {
      setSaving(false)
    }
  }

  async function copyPrompt() {
    if (!activeChapter) return
    await saveChapter()
    const built = await api.buildChapterPrompt(activeChapter.id)
    await navigator.clipboard.writeText(built.prompt)
    onNotify(
      `3-Layer Prompt Copy လုပ်ပြီးပါပြီ (Glossary ${built.matchedGlossaryCount}/${built.totalGlossaryCount} ခု · Style Samples ${built.matchedSampleCount} ခု ပါဝင်သည်)`,
    )
  }

  async function runTranslate() {
    if (!activeChapter || translating) return
    setTranslating(true)
    try {
      await api.updateChapter({ chapterId: activeChapter.id, title, sourceText, translatedText, status })
      const res = await api.runChapterTranslation(activeChapter.id)
      setActiveChapter(res.chapter)
      setTranslatedText(res.chapter.translatedText)
      setStatus(res.chapter.status)
      setChapters(await api.listChapters(book.id))
      onBookUpdated()
      onNotify(
        `${res.providerLabel} ဖြင့် ဘာသာပြန်ပြီးပါပြီ (Glossary ${res.matchedGlossaryCount} ခု · Samples ${res.matchedSampleCount} ခု)`,
      )
    } catch (e) {
      onNotify(String(e))
    } finally {
      setTranslating(false)
    }
  }

  async function runQaFix() {
    if (!activeChapter || fixingQa) return
    setFixingQa(true)
    try {
      await api.updateChapter({ chapterId: activeChapter.id, title, sourceText, translatedText, status })
      const res = await api.runChapterQaFix(activeChapter.id)
      setActiveChapter(res.chapter)
      setTranslatedText(res.chapter.translatedText)
      setChapters(await api.listChapters(book.id))
      onNotify(`English/CJK ကျန်နေသော စာပိုဒ် ${res.fixedParagraphs} ပိုဒ်ကို မြန်မာစစ်စစ် ပြန်ပြင်ပြီးပါပြီ။`)
    } catch (e) {
      onNotify(String(e))
    } finally {
      setFixingQa(false)
    }
  }

  async function addSelectedJunk() {
    const selection = window.getSelection()?.toString().trim()
    if (!selection) return onNotify('မူရင်းစာထဲက ဖျက်ချင်တဲ့ ကြော်ငြာစာကြောင်းကို အရင် Select လုပ်ပါ။')
    await api.addJunkPattern(selection)
    if (activeChapter) {
      const [updated, removed] = await api.recleanChapterSource(activeChapter.id)
      setActiveChapter(updated)
      setSourceText(updated.sourceText)
      onNotify(`Junk Filter ထဲ ထည့်ပြီး စာကြောင်း ${removed} ကြောင်း ရှင်းလိုက်ပါပြီ။`)
    }
  }

  async function saveAsStyleSample() {
    const profileId = book.styleProfileIds[0]
    if (!profileId) return onNotify('ဒီစာအုပ်မှာ Genre Style Profile အရင်ရွေးထားပါ။')
    if (!sourceText.trim() || !translatedText.trim()) return onNotify('မူရင်းနှင့် ဘာသာပြန် နှစ်ခုလုံး ရှိရပါမည်။')
    const srcSample = sourceText.split(/\n\n+/).slice(0, 2).join('\n\n')
    const tgtSample = translatedText.split(/\n\n+/).slice(0, 2).join('\n\n')
    await api.addStyleSample({
      profileId,
      sourceExcerpt: srcSample,
      translatedExcerpt: tgtSample,
      note: `${book.title} · Ch.${activeChapter?.chapterNo ?? ''}`,
    })
    const pName = profiles.find(p => p.id === profileId)?.name ?? 'Style Profile'
    onNotify(`"${pName}" ထဲသို့ Style Sample အဖြစ် သိမ်းပြီးပါပြီ!`)
  }

  async function runUrlImport() {
    if (!importUrl.trim()) return
    setImporting(true)
    try {
      const hasTemplate = importUrl.includes('{n}')
      const start = Number(urlRangeFrom)
      const end = Number(urlRangeTo)
      if (hasTemplate && Number.isInteger(start) && Number.isInteger(end) && end >= start && end - start <= 300) {
        let imported = 0
        let cleaned = 0
        for (let n = start; n <= end; n++) {
          const url = importUrl.replaceAll('{n}', String(n))
          try {
            const res = await api.importChapterUrl(book.id, url, importTitle ? `${importTitle} ${n}` : undefined)
            imported += res.importedCount
            cleaned += res.cleanedJunkLines
          } catch {
            // Continue to next chapter URL on transient 404/error
          }
        }
        setImportMode(null)
        setImportUrl('')
        setImportTitle('')
        setUrlRangeFrom('')
        setUrlRangeTo('')
        await refreshBookData()
        onBookUpdated()
        onNotify(`URL Range မှ အခန်း ${imported} ခန်း ဆွဲပြီးပါပြီ (ကြော်ငြာ ${cleaned} ကြောင်း ရှင်းထားသည်)။`)
      } else {
        const res = await api.importChapterUrl(book.id, importUrl, importTitle)
        setImportMode(null)
        setImportUrl('')
        setImportTitle('')
        await refreshBookData()
        onBookUpdated()
        onNotify(`URL မှ အခန်း ${res.importedCount} ခန်း ဆွဲပြီးပါပြီ (ကြော်ငြာ ${res.cleanedJunkLines} ကြောင်း ဖျက်ထားသည်)။`)
      }
    } catch (e) {
      onNotify(String(e))
    } finally {
      setImporting(false)
    }
  }

  async function runPrescan() {
    if (prescanning) return
    setPrescanning(true)
    try {
      const res = await api.prescanBookGlossary(book.id, 5)
      setGlossary(await api.listGlossary(book.id))
      onBookUpdated()
      onNotify(`ပထမအခန်းများမှ Glossary အသစ် ${res.addedCount} ခု (Auto) ထုတ်ပြီးပါပြီ။`)
    } catch (e) {
      onNotify(String(e))
    } finally {
      setPrescanning(false)
    }
  }

  async function runApproveTerm(id: string) {
    await api.approveGlossaryTerm(id)
    setGlossary(await api.listGlossary(book.id))
  }

  async function runApproveAll() {
    const count = await api.approveAllGlossary(book.id)
    setGlossary(await api.listGlossary(book.id))
    onNotify(`Auto Glossary ${count} ခုလုံး Approve လုပ်ပြီးပါပြီ။`)
  }

  async function runReplaceAll() {
    if (!findText.trim()) return
    const res = await api.replaceInBookChapters(book.id, findText, replaceText)
    setReplaceOpen(false)
    setFindText('')
    setReplaceText('')
    if (activeChapter) await openChapter(activeChapter.id)
    setChapters(await api.listChapters(book.id))
    onNotify(`အခန်း ${res.updatedChapters} ခန်းတွင် စုစုပေါင်း ${res.totalReplacements} နေရာ ပြောင်းပြီးပါပြီ။`)
  }

  async function runExportXlsx() {
    try {
      const res = await api.pickAndExportBookXlsx(book.id, book.title || 'novel-export')
      if (!res) return
      onNotify(`MM Novel Comic Excel Export ပြီးပါပြီ (အခန်း ${res.chapterCount} · Glossary ${res.glossaryCount})`)
    } catch (e) {
      onNotify(String(e))
    }
  }

  async function startBatchTranslate() {
    const fromNo = Number(batchFrom)
    const toNo = Number(batchTo)
    const queue = chapters.filter(c => {
      if (Number.isInteger(fromNo) && c.chapterNo < fromNo) return false
      if (Number.isInteger(toNo) && toNo > 0 && c.chapterNo > toNo) return false
      if (batchSkipTranslated && c.status !== 'draft') return false
      return true
    })
    if (queue.length === 0) return onNotify('Batch ပြန်ရန် အခန်းမရှိပါ (Skip already translated စစ်ကြည့်ပါ)။')

    batchStopRef.current = false
    batchPauseRef.current = false
    setBatchRunning(true)
    setBatchPaused(false)
    setBatchLogs([])
    setBatchProgress({ done: 0, total: queue.length, current: '' })

    let done = 0
    for (const item of queue) {
      while (batchPauseRef.current && !batchStopRef.current) {
        await new Promise(r => setTimeout(r, 250))
      }
      if (batchStopRef.current) break

      setBatchProgress({ done, total: queue.length, current: `Ch. ${item.chapterNo} — ${item.title}` })
      try {
        const tr = await api.runChapterTranslation(item.id)
        let logLine = `✓ Ch.${item.chapterNo} translated (Glossary ${tr.matchedGlossaryCount})`
        if (batchAutoQaFix && (tr.chapter.qaReport.englishCount > 0 || tr.chapter.qaReport.cjkCount > 0)) {
          try {
            const fixed = await api.runChapterQaFix(item.id)
            logLine += ` · QA fixed ${fixed.fixedParagraphs}p`
          } catch {
            logLine += ' · QA fix skipped'
          }
        }
        if (batchAutoGlossary) {
          try {
            const ex = await api.extractChapterGlossary(item.id, true)
            if (ex.addedCount > 0) logLine += ` · +${ex.addedCount} Auto Glossary`
          } catch {
            logLine += ' · Glossary extract skipped'
          }
        }
        setBatchLogs(prev => [logLine, ...prev].slice(0, 60))
      } catch (err) {
        setBatchLogs(prev => [`✗ Ch.${item.chapterNo} failed: ${String(err)}`, ...prev].slice(0, 60))
      }
      done += 1
      setBatchProgress({ done, total: queue.length, current: `Ch. ${item.chapterNo}` })
      setChapters(await api.listChapters(book.id))
      setGlossary(await api.listGlossary(book.id))
    }

    setBatchRunning(false)
    setBatchPaused(false)
    if (activeChapter) await openChapter(activeChapter.id)
    onBookUpdated()
    onNotify(batchStopRef.current ? `Batch ရပ်လိုက်ပါပြီ (${done}/${queue.length})` : `Batch ဘာသာပြန် ပြီးစီးပါပြီ (${done}/${queue.length})!`)
  }

  async function runTextImport() {
    if (!importText.trim()) return
    setImporting(true)
    try {
      const res = await api.importChapterText(book.id, importTitle, importText)
      setImportMode(null)
      setImportTitle('')
      setImportText('')
      await refreshBookData()
      onBookUpdated()
      onNotify(`အခန်းထည့်ပြီးပါပြီ (ကြော်ငြာ ${res.cleanedJunkLines} ကြောင်း ရှင်းထားသည်)။`)
    } catch (e) {
      onNotify(String(e))
    } finally {
      setImporting(false)
    }
  }

  async function runEpubImport() {
    setImporting(true)
    try {
      const res = await api.pickAndImportEpub(book.id)
      if (!res) return
      await refreshBookData()
      onBookUpdated()
      onNotify(`EPUB မှ အခန်း ${res.importedCount} ခန်း Import လုပ်ပြီးပါပြီ (skipped ${res.skippedCount}, ads cleaned ${res.cleanedJunkLines})။`)
    } catch (e) {
      onNotify(String(e))
    } finally {
      setImporting(false)
    }
  }

  async function submitGlossaryTerm() {
    if (!termForm.original.trim() || !termForm.translation.trim()) {
      return onNotify('မူရင်းစာလုံးနှင့် မြန်မာဘာသာပြန် နှစ်ခုလုံး ထည့်ပါ။')
    }
    await api.saveGlossaryTerm({ ...termForm, bookId: book.id })
    setNewTermOpen(false)
    setTermForm({
      id: '',
      bookId: book.id,
      category: termForm.category,
      original: '',
      translation: '',
      gender: '',
      pronounSelf: '',
      pronounOther: '',
      voice: '',
      note: '',
      sortOrder: 0,
    })
    setGlossary(await api.listGlossary(book.id))
    onBookUpdated()
    onNotify('Glossary term သိမ်းပြီးပါပြီ။')
  }

  async function deleteTerm(id: string) {
    await api.deleteGlossaryTerm(id)
    setGlossary(await api.listGlossary(book.id))
    onBookUpdated()
  }

  async function removeChapter(ch: ChapterSummary) {
    if (!confirm(`Ch. ${ch.chapterNo} ("${ch.title}") ကို ဖျက်မှာ သေချာပါသလား?`)) return
    await api.deleteChapter(ch.id)
    await refreshBookData(activeChapter?.id === ch.id ? undefined : activeChapter?.id)
    onBookUpdated()
    onNotify(`Ch. ${ch.chapterNo} ကို ဖျက်ပြီးပါပြီ။`)
  }

  async function clearAllChapters() {
    if (chapters.length === 0) return
    if (!confirm(`ဒီစာအုပ်ထဲက အခန်း ${chapters.length} ခန်းလုံးကို ဖျက်ပစ်မှာ သေချာပါသလား?`)) return
    for (const ch of chapters) {
      await api.deleteChapter(ch.id)
    }
    setActiveChapter(null)
    await refreshBookData()
    onBookUpdated()
    onNotify(`အခန်း ${chapters.length} ခန်းလုံးကို ဖျက်ပြီးပါပြီ။`)
  }

  const filteredGlossary = gCategory === 'all' ? glossary : glossary.filter(g => g.category === gCategory)
  const autoGlossaryCount = glossary.filter(g => g.status === 'auto').length
  const bookProfileNames = profiles.filter(p => book.styleProfileIds.includes(p.id)).map(p => p.name)

  return (
    <>
      <div className="ws-topbar">
        <div style={{ display: 'flex', alignItems: 'center', gap: 10, minWidth: 0 }}>
          <button type="button" className="btn-secondary" onClick={onBack}>
            <ArrowLeft size={15} /> စာအုပ်များ
          </button>
          <div style={{ minWidth: 0 }}>
            <strong style={{ display: 'block', fontSize: 15, whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis' }}>
              {book.title}
            </strong>
            <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
              {bookProfileNames.map(n => <span key={n} className="pill">{n}</span>)}
            </div>
          </div>
        </div>
        <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap', alignItems: 'center' }}>
          {renderAiModelControls(true)}
          <button
            type="button"
            className="btn-secondary"
            disabled={importing}
            onClick={() => {
              if (!importUrl && book.sourceUrl) setImportUrl(book.sourceUrl)
              setImportMode('url')
            }}
          >
            <Globe size={14} /> URL
          </button>
          <button type="button" className="btn-secondary" disabled={importing} onClick={() => void runEpubImport()}>
            <Upload size={14} /> EPUB
          </button>
          <button type="button" className="btn-secondary" disabled={importing} onClick={() => setImportMode('text')}>
            <FileText size={14} /> Text
          </button>
          <button
            type="button"
            className="btn-secondary"
            onClick={() => {
              const firstDraft = chapters.find(c => c.status === 'draft')
              setBatchFrom(String(firstDraft?.chapterNo ?? chapters[0]?.chapterNo ?? 1))
              setBatchTo(String(chapters[chapters.length - 1]?.chapterNo ?? 10))
              setBatchOpen(true)
            }}
          >
            <Layers size={14} /> Batch Translate
          </button>
          <button type="button" className="btn" onClick={() => void runExportXlsx()}>
            <Download size={14} /> Export .xlsx
          </button>
        </div>
      </div>

      <div className="ws-body">
        {/* Left: Chapters */}
        <aside className="ws-chapters">
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', padding: '0 4px', gap: 6 }}>
            <strong style={{ fontSize: 12, color: 'var(--muted)' }}>အခန်းများ ({chapters.length})</strong>
            {chapters.length > 0 && (
              <button
                type="button"
                className="btn-secondary"
                style={{ minHeight: 24, padding: '0 7px', fontSize: 11, color: 'var(--danger, #f87171)' }}
                onClick={() => void clearAllChapters()}
                title="အခန်းအားလုံး ဖျက်မည်"
              >
                <Trash2 size={11} /> Clear All
              </button>
            )}
          </div>
          {chapters.length > 0 && (() => {
            const draftCount = chapters.filter(c => c.status === 'draft').length
            const doneCount = chapters.length - draftCount
            return (
              <div style={{ display: 'flex', flexDirection: 'column', gap: 6, marginTop: 6, marginBottom: 4 }}>
                <div style={{ display: 'grid', gridTemplateColumns: 'repeat(3, 1fr)', gap: 4 }}>
                  {(
                    [
                      ['all', `အားလုံး (${chapters.length})`],
                      ['draft', `ကျန် (${draftCount})`],
                      ['done', `ပြီး (${doneCount})`],
                    ] as const
                  ).map(([key, label]) => (
                    <button
                      key={key}
                      type="button"
                      className={chapterFilter === key ? 'btn' : 'btn-secondary'}
                      style={{ minHeight: 24, padding: '0 4px', fontSize: 10.5, justifyContent: 'center' }}
                      onClick={() => setChapterFilter(key)}
                      title={
                        key === 'draft'
                          ? 'ပြန်ပြီးသားအခန်းများကို ဖျောက်ပြီး မပြန်ရသေးတာပဲ ပြမည်'
                          : key === 'done'
                            ? 'ဘာသာပြန်ပြီးသား အခန်းများပဲ ပြမည်'
                            : 'အခန်းအားလုံး ပြမည်'
                      }
                    >
                      {label}
                    </button>
                  ))}
                </div>
                {chapters.length > 10 && (
                  <input
                    value={chapterSearch}
                    onChange={e => setChapterSearch(e.target.value)}
                    placeholder="အခန်းနံပါတ် / ခေါင်းစဉ် ရှာ..."
                    style={{
                      width: '100%',
                      padding: '4px 8px',
                      fontSize: 11.5,
                      borderRadius: 6,
                      border: '1px solid var(--border)',
                      background: 'var(--bg)',
                      color: 'inherit',
                      boxSizing: 'border-box',
                    }}
                  />
                )}
              </div>
            )
          })()}
          {chapters.length === 0 ? (
            <p style={{ fontSize: 12, color: 'var(--muted)', padding: 6 }}>
              အပေါ်က URL / EPUB / Text ခလုတ်နဲ့ အခန်းထည့်ပါ။
            </p>
          ) : (() => {
            const q = chapterSearch.trim().toLowerCase()
            const visibleChapters = chapters.filter(ch => {
              if (chapterFilter === 'draft' && ch.status !== 'draft') return false
              if (chapterFilter === 'done' && ch.status === 'draft') return false
              if (q && !`ch. ${ch.chapterNo} ${ch.chapterNo} ${ch.title}`.toLowerCase().includes(q)) return false
              return true
            })
            if (visibleChapters.length === 0) {
              return (
                <div style={{ fontSize: 12, color: 'var(--muted)', padding: 10, textAlign: 'center' }}>
                  <p style={{ margin: '0 0 6px' }}>
                    {chapterFilter === 'draft'
                      ? 'မပြန်ရသေးတဲ့ အခန်း မကျန်တော့ပါ။'
                      : 'ကိုက်ညီတဲ့ အခန်း မတွေ့ပါ။'}
                  </p>
                  <button
                    type="button"
                    className="btn-secondary"
                    style={{ minHeight: 24, fontSize: 11, padding: '0 8px' }}
                    onClick={() => {
                      setChapterFilter('all')
                      setChapterSearch('')
                    }}
                  >
                    အားလုံး ပြန်ပြမည်
                  </button>
                </div>
              )
            }
            return visibleChapters.map(ch => (
              <div
                key={ch.id}
                className={`chapter-item ${ch.id === activeChapter?.id ? 'active' : ''}`}
                style={{ display: 'flex', alignItems: 'center', gap: 4, cursor: 'pointer' }}
                onClick={() => void openChapter(ch.id)}
              >
                <div style={{ flex: 1, minWidth: 0, display: 'flex', flexDirection: 'column', gap: 2 }}>
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 6 }}>
                    <strong style={{ fontSize: 13 }}>Ch. {ch.chapterNo}</strong>
                    {ch.qaWarningCount > 0 ? (
                      <span className="pill warn">QA {ch.qaWarningCount}</span>
                    ) : ch.status === 'reviewed' ? (
                      <span className="pill ok">Done</span>
                    ) : ch.status === 'translated' ? (
                      <span className="pill ok">✓</span>
                    ) : null}
                  </div>
                  <span style={{ fontSize: 12, color: 'var(--muted)', whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis' }}>
                    {ch.title}
                  </span>
                </div>
                <button
                  type="button"
                  style={{ background: 'transparent', border: 0, color: 'var(--muted)', cursor: 'pointer', padding: 4, flexShrink: 0 }}
                  title="ဒီအခန်းကို ဖျက်မည်"
                  aria-label="Delete chapter"
                  onClick={e => {
                    e.stopPropagation()
                    void removeChapter(ch)
                  }}
                >
                  <Trash2 size={13} />
                </button>
              </div>
            ))
          })()}
        </aside>

        {/* Center: Editor */}
        <section className="ws-editor-col">
          {!activeChapter ? (
            <div style={{ margin: 'auto', textAlign: 'center', color: 'var(--muted)', padding: 24 }}>
              <BookOpen size={36} style={{ opacity: 0.45 }} />
              <p>ဘာသာပြန်ရန် အခန်းတစ်ခန်းကို ရွေးပါ သို့မဟုတ် Import လုပ်ပါ။</p>
            </div>
          ) : (
            <>
              <div className="ws-editor-toolbar">
                <input
                  style={{ flex: 1, minWidth: 160, padding: '7px 10px', borderRadius: 8, border: '1px solid var(--border)', background: 'var(--bg)' }}
                  value={title}
                  onChange={e => setTitle(e.target.value)}
                />
                <select
                  style={{ padding: '7px 10px', borderRadius: 8, border: '1px solid var(--border)', background: 'var(--bg)' }}
                  value={status}
                  onChange={e => setStatus(e.target.value)}
                >
                  <option value="draft">Draft</option>
                  <option value="translated">Translated</option>
                  <option value="reviewed">Reviewed</option>
                </select>
                <button type="button" className="btn-secondary" onClick={() => void addSelectedJunk()} title="Select ထားတဲ့ ကြော်ငြာစာကြောင်းကို Junk Filter ထဲထည့်ပြီး ရှင်းမည်">
                  <Filter size={14} /> Add Junk
                </button>
                <button type="button" className="btn-secondary" onClick={() => void saveAsStyleSample()} title="ဒီအခန်းရဲ့ ဘာသာပြန်ဟန်ကို Style Sample အဖြစ် မှတ်ထားမည်">
                  <Sparkles size={14} /> Save Style
                </button>
                <button type="button" className="btn-secondary" onClick={() => void copyPrompt()} disabled={translating}>
                  <ClipboardCopy size={14} /> Copy Prompt
                </button>
                {renderAiModelControls(false)}
                <button type="button" className="btn" onClick={() => void runTranslate()} disabled={translating || fixingQa}>
                  <Languages size={14} /> {translating ? 'Translating…' : 'Translate (AI)'}
                </button>
                <button type="button" className="btn-secondary" onClick={() => void saveChapter()} disabled={saving || translating}>
                  <Save size={14} /> {saving ? 'Saving…' : 'Save'}
                </button>
              </div>

              {(activeChapter.qaReport.englishCount > 0 || activeChapter.qaReport.cjkCount > 0) && (
                <div className="ws-qa-bar">
                  <AlertTriangle size={15} />
                  <strong>QA Warning:</strong>
                  {activeChapter.qaReport.englishCount > 0 && (
                    <span>English စာလုံး {activeChapter.qaReport.englishCount} ခု</span>
                  )}
                  {activeChapter.qaReport.cjkCount > 0 && (
                    <span>CJK စာလုံး {activeChapter.qaReport.cjkCount} ခု</span>
                  )}
                  <span style={{ opacity: 0.9 }}>
                    ({activeChapter.qaReport.issues.slice(0, 6).map(i => `L${i.line}:${i.token}`).join(', ')})
                  </span>
                  <button
                    type="button"
                    className="btn-secondary"
                    style={{ marginLeft: 'auto', minHeight: 28, fontSize: 12, padding: '0 10px' }}
                    disabled={fixingQa || translating}
                    onClick={() => void runQaFix()}
                  >
                    <Wand2 size={13} /> {fixingQa ? 'Fixing…' : 'Fix English/CJK (AI)'}
                  </button>
                </div>
              )}

              <div className="ws-panes">
                <div className="ws-pane">
                  <div className="ws-pane-head">
                    <span>မူရင်း (Source)</span>
                    <span>{sourceText.length.toLocaleString()} chars</span>
                  </div>
                  <textarea value={sourceText} onChange={e => setSourceText(e.target.value)} />
                </div>
                <div className="ws-pane">
                  <div className="ws-pane-head">
                    <span>မြန်မာဘာသာပြန် (Burmese)</span>
                    <span>{translatedText.length.toLocaleString()} chars</span>
                  </div>
                  <textarea
                    value={translatedText}
                    onChange={e => setTranslatedText(e.target.value)}
                    placeholder="Copy Prompt နှိပ်ပြီး AI ဆီက ပြန်လာတဲ့ မြန်မာစာကို ဒီမှာ Paste ထည့်နိုင်ပါတယ် (Phase 2 မှာ CLI/API Auto-Translate ချိတ်ပေးပါမယ်)..."
                  />
                </div>
              </div>
            </>
          )}
        </section>

        {/* Right: Per-Book Glossary */}
        <aside className="ws-glossary">
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 6 }}>
            <strong style={{ fontSize: 13 }}>Glossary ({glossary.length})</strong>
            <div style={{ display: 'flex', gap: 4 }}>
              <button
                type="button"
                className="btn-secondary"
                style={{ minHeight: 28, padding: '0 7px', fontSize: 11 }}
                disabled={prescanning || chapters.length === 0}
                onClick={() => void runPrescan()}
                title="ပထမ ၅ ခန်းကို Pre-scan ဖတ်ပြီး Main Glossary ကြိုထုတ်မည်"
              >
                <ScanSearch size={12} /> {prescanning ? '…' : 'Pre-Scan'}
              </button>
              <button
                type="button"
                className="btn-secondary"
                style={{ minHeight: 28, padding: '0 7px', fontSize: 11 }}
                onClick={() => setReplaceOpen(true)}
                title="အခန်းအားလုံးတွင် စာလုံးရှာဖွေပြောင်းလဲရန်"
              >
                <Replace size={12} />
              </button>
              <button type="button" className="btn-secondary" style={{ minHeight: 28, padding: '0 7px', fontSize: 11 }} onClick={() => setNewTermOpen(v => !v)}>
                <Plus size={12} />
              </button>
            </div>
          </div>

          {autoGlossaryCount > 0 && (
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 6, padding: '6px 8px', borderRadius: 8, background: 'var(--warn-bg)', fontSize: 11, color: 'var(--warn)' }}>
              <span>Auto အသစ် {autoGlossaryCount} ခု (သုံးနေဆဲ)</span>
              <button type="button" className="btn-secondary" style={{ minHeight: 24, padding: '0 7px', fontSize: 11 }} onClick={() => void runApproveAll()}>
                <CheckCheck size={12} /> Approve All
              </button>
            </div>
          )}

          <select
            style={{ padding: '7px 9px', borderRadius: 8, border: '1px solid var(--border)', background: 'var(--bg)', fontSize: 12 }}
            value={gCategory}
            onChange={e => setGCategory(e.target.value as GlossaryCategory | 'all')}
          >
            <option value="all">အမျိုးအစားအားလုံး ({glossary.length})</option>
            {GLOSSARY_CATEGORIES.map(c => (
              <option key={c.id} value={c.id}>{c.label}</option>
            ))}
          </select>

          {newTermOpen && (
            <div className="card" style={{ padding: 10, display: 'flex', flexDirection: 'column', gap: 8, background: 'var(--bg)' }}>
              <select
                value={termForm.category}
                onChange={e => setTermForm({ ...termForm, category: e.target.value })}
                style={{ padding: 6, borderRadius: 6, border: '1px solid var(--border)', background: 'var(--surface)' }}
              >
                {GLOSSARY_CATEGORIES.map(c => <option key={c.id} value={c.id}>{c.label}</option>)}
              </select>
              <input placeholder="မူရင်း (ဥပမာ Lin Feng / Nascent Soul)" value={termForm.original} onChange={e => setTermForm({ ...termForm, original: e.target.value })} style={{ padding: 7, borderRadius: 6, border: '1px solid var(--border)', background: 'var(--surface)' }} />
              <input placeholder="မြန်မာ (ဥပမာ လင်းဖုန်း / နာဆင့်ဆိုးလ်)" value={termForm.translation} onChange={e => setTermForm({ ...termForm, translation: e.target.value })} style={{ padding: 7, borderRadius: 6, border: '1px solid var(--border)', background: 'var(--surface)' }} />
              {termForm.category === 'characters' && (
                <>
                  <input placeholder="ကိုယ်သုံး / သူများခေါ် (ဥပမာ ကျုပ် / မင်း)" value={termForm.pronounSelf} onChange={e => setTermForm({ ...termForm, pronounSelf: e.target.value })} style={{ padding: 7, borderRadius: 6, border: '1px solid var(--border)', background: 'var(--surface)' }} />
                  <input placeholder="ပြောဟန် / Voice (ဥပမာ အေးစက်မာနကြီး)" value={termForm.voice} onChange={e => setTermForm({ ...termForm, voice: e.target.value })} style={{ padding: 7, borderRadius: 6, border: '1px solid var(--border)', background: 'var(--surface)' }} />
                </>
              )}
              <input placeholder="မှတ်ချက် (Optional)" value={termForm.note} onChange={e => setTermForm({ ...termForm, note: e.target.value })} style={{ padding: 7, borderRadius: 6, border: '1px solid var(--border)', background: 'var(--surface)' }} />
              <button type="button" className="btn" onClick={() => void submitGlossaryTerm()}>
                <Save size={13} /> Save Term
              </button>
            </div>
          )}

          <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
            {filteredGlossary.map(term => (
              <div
                key={term.id}
                style={{
                  padding: '8px 10px',
                  borderRadius: 8,
                  background: 'var(--bg)',
                  border: '1px solid var(--border)',
                  fontSize: 12,
                }}
              >
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'start', gap: 6 }}>
                  <div>
                    <strong style={{ color: 'var(--accent)' }}>{term.original}</strong>
                    <span> → </span>
                    <strong>{term.translation}</strong>
                    {term.status === 'auto' && <span className="pill warn" style={{ marginLeft: 5, fontSize: 10 }}>Auto</span>}
                  </div>
                  <div style={{ display: 'flex', gap: 2 }}>
                    {term.status === 'auto' && (
                      <button
                        type="button"
                        onClick={() => void runApproveTerm(term.id)}
                        style={{ background: 'transparent', border: 0, color: 'var(--ok)', cursor: 'pointer', padding: 2 }}
                        title="Approve term"
                      >
                        <Check size={13} />
                      </button>
                    )}
                    <button
                      type="button"
                      onClick={() => void deleteTerm(term.id)}
                      style={{ background: 'transparent', border: 0, color: 'var(--muted)', cursor: 'pointer', padding: 2 }}
                      aria-label="Delete term"
                    >
                      <Trash2 size={13} />
                    </button>
                  </div>
                </div>
                {(term.pronounSelf || term.voice || term.note) && (
                  <div style={{ color: 'var(--muted)', marginTop: 3 }}>
                    {[term.pronounSelf, term.voice, term.note].filter(Boolean).join(' · ')}
                  </div>
                )}
              </div>
            ))}
          </div>
        </aside>
      </div>

      {importMode && (
        <div className="modal-backdrop" onClick={() => { if (!tocImporting) setImportMode(null) }}>
          <div className="modal-box" style={{ maxWidth: importMode === 'url' ? 680 : 560 }} onClick={e => e.stopPropagation()}>
            <h2 style={{ margin: 0, fontSize: 17 }}>
              {importMode === 'url' ? 'Webnovel URL မှ အခန်းဆွဲရန်' : 'Raw Text အခန်းထည့်ရန်'}
            </h2>

            {importMode === 'url' ? (
              <>
                <div style={{ display: 'flex', gap: 6 }}>
                  <button
                    type="button"
                    className={urlTab === 'toc' ? 'btn' : 'btn-secondary'}
                    style={{ minHeight: 32, fontSize: 12 }}
                    disabled={tocImporting}
                    onClick={() => setUrlTab('toc')}
                  >
                    Book Link မှ အခန်းစာရင်းရှာမည် (TOC)
                  </button>
                  <button
                    type="button"
                    className={urlTab === 'direct' ? 'btn' : 'btn-secondary'}
                    style={{ minHeight: 32, fontSize: 12 }}
                    disabled={tocImporting}
                    onClick={() => setUrlTab('direct')}
                  >
                    Single / {'{n}'} Pattern URL
                  </button>
                </div>

                {urlTab === 'toc' ? (
                  <>
                    <div className="field">
                      <span>Book / Table of Contents URL</span>
                      <div style={{ display: 'flex', gap: 8 }}>
                        <input
                          style={{ flex: 1 }}
                          value={importUrl}
                          disabled={tocImporting}
                          onChange={e => setImportUrl(e.target.value)}
                          placeholder="https://www.royalroad.com/fiction/... သို့မဟုတ် Novel Book URL"
                        />
                        <button
                          type="button"
                          className="btn"
                          disabled={tocScanning || tocImporting || !importUrl.trim()}
                          onClick={() => void runTocScan()}
                        >
                          <ScanSearch size={14} /> {tocScanning ? 'Scanning…' : 'Scan Chapters'}
                        </button>
                      </div>
                    </div>

                    {tocWarning && (
                      <div style={{ padding: '10px 12px', borderRadius: 8, background: 'var(--warn-bg)', color: 'var(--warn)', fontSize: 12, lineHeight: 1.5 }}>
                        {tocWarning}
                      </div>
                    )}

                    {tocChapters.length > 0 && (
                      <>
                        {tocBookTitle && (
                          <div style={{ fontSize: 13, fontWeight: 600 }}>{tocBookTitle}</div>
                        )}
                        <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'center' }}>
                          <div style={{ position: 'relative', flex: '1 1 180px' }}>
                            <Search size={13} style={{ position: 'absolute', left: 9, top: '50%', transform: 'translateY(-50%)', color: 'var(--muted)' }} />
                            <input
                              style={{ width: '100%', padding: '6px 8px 6px 28px', borderRadius: 8, border: '1px solid var(--border)', background: 'var(--bg)', fontSize: 12 }}
                              placeholder="Search chapters..."
                              value={tocSearch}
                              onChange={e => setTocSearch(e.target.value)}
                            />
                          </div>
                          <div style={{ display: 'flex', alignItems: 'center', gap: 4 }}>
                            <input
                              type="number"
                              min={1}
                              max={tocChapters.length}
                              style={{ width: 64, padding: '6px 8px', borderRadius: 8, border: '1px solid var(--border)', background: 'var(--bg)', fontSize: 12 }}
                              value={tocRangeFrom}
                              onChange={e => setTocRangeFrom(e.target.value)}
                              placeholder="From"
                            />
                            <span style={{ fontSize: 12, color: 'var(--muted)' }}>–</span>
                            <input
                              type="number"
                              min={1}
                              max={tocChapters.length}
                              style={{ width: 64, padding: '6px 8px', borderRadius: 8, border: '1px solid var(--border)', background: 'var(--bg)', fontSize: 12 }}
                              value={tocRangeTo}
                              onChange={e => setTocRangeTo(e.target.value)}
                              placeholder="To"
                            />
                            <button type="button" className="btn-secondary" style={{ minHeight: 30, fontSize: 12 }} onClick={applyTocRange}>
                              Range ရွေးမည်
                            </button>
                          </div>
                        </div>

                        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', fontSize: 12 }}>
                          <label style={{ display: 'flex', alignItems: 'center', gap: 6, cursor: 'pointer' }}>
                            <input
                              type="checkbox"
                              checked={tocSelected.length === tocChapters.length}
                              onChange={e =>
                                setTocSelected(e.target.checked ? tocChapters.map(c => c.index) : [])
                              }
                            />
                            <strong>{tocSelected.length} of {tocChapters.length} selected</strong>
                          </label>
                          <button
                            type="button"
                            className="btn-secondary"
                            style={{ minHeight: 26, fontSize: 11, padding: '0 8px' }}
                            onClick={() => setTocSelected([])}
                          >
                            Clear
                          </button>
                        </div>

                        <div style={{ maxHeight: 240, overflow: 'auto', borderRadius: 8, border: '1px solid var(--border)', background: 'var(--bg)', padding: 6, display: 'flex', flexDirection: 'column', gap: 3 }}>
                          {tocChapters
                            .filter(c => !tocSearch.trim() || c.title.toLowerCase().includes(tocSearch.trim().toLowerCase()))
                            .map(ch => {
                              const checked = tocSelected.includes(ch.index)
                              return (
                                <label
                                  key={ch.index}
                                  style={{
                                    display: 'flex',
                                    alignItems: 'center',
                                    gap: 8,
                                    padding: '5px 8px',
                                    borderRadius: 6,
                                    fontSize: 12,
                                    cursor: 'pointer',
                                    background: checked ? 'rgba(246, 202, 132, 0.08)' : 'transparent',
                                  }}
                                >
                                  <input
                                    type="checkbox"
                                    checked={checked}
                                    disabled={tocImporting}
                                    onChange={() => toggleTocIndex(ch.index)}
                                  />
                                  <span style={{ color: 'var(--muted)', minWidth: 32 }}>#{ch.index}</span>
                                  <span style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>{ch.title}</span>
                                </label>
                              )
                            })}
                        </div>
                      </>
                    )}

                    {tocProgress.total > 0 && (
                      <div className="card" style={{ padding: 10, background: 'var(--bg)' }}>
                        <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: 12, marginBottom: 6 }}>
                          <span style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>{tocProgress.current}</span>
                          <strong>{tocProgress.done} of {tocProgress.total} ready</strong>
                        </div>
                        <progress value={tocProgress.done} max={tocProgress.total} style={{ width: '100%', height: 8, accentColor: 'var(--gold)' }} />
                      </div>
                    )}

                    <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
                      {tocImporting ? (
                        <button type="button" className="btn-danger" onClick={() => { tocStopRef.current = true }}>
                          <Square size={13} /> Stop
                        </button>
                      ) : (
                        <>
                          <button type="button" className="btn-secondary" onClick={() => setImportMode(null)}>ပိတ်မည်</button>
                          <button
                            type="button"
                            className="btn"
                            disabled={tocSelected.length === 0}
                            onClick={() => void runTocImportSelected()}
                          >
                            Import Selected ({tocSelected.length})
                          </button>
                        </>
                      )}
                    </div>
                  </>
                ) : (
                  <>
                    <div className="field">
                      <span>အခန်းခေါင်းစဉ် (Optional)</span>
                      <input value={importTitle} onChange={e => setImportTitle(e.target.value)} placeholder="မထည့်ရင် အလိုအလျောက် သတ်မှတ်မည်" />
                    </div>
                    <div className="field">
                      <span>Chapter URL (Batch ဆွဲချင်ရင် ဥပမာ https://site.com/ch-{'{n}'} လို့ရေးပါ)</span>
                      <input value={importUrl} onChange={e => setImportUrl(e.target.value)} placeholder="https://example.com/novel/chapter-{n}" />
                    </div>
                    {importUrl.includes('{n}') && (
                      <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 10 }}>
                        <div className="field">
                          <span>From Chapter #</span>
                          <input type="number" min={1} value={urlRangeFrom} onChange={e => setUrlRangeFrom(e.target.value)} placeholder="1" />
                        </div>
                        <div className="field">
                          <span>To Chapter #</span>
                          <input type="number" min={1} value={urlRangeTo} onChange={e => setUrlRangeTo(e.target.value)} placeholder="50" />
                        </div>
                      </div>
                    )}
                    <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
                      <button type="button" className="btn-secondary" onClick={() => setImportMode(null)}>ပိတ်မည်</button>
                      <button type="button" className="btn" disabled={importing} onClick={() => void runUrlImport()}>
                        {importing ? 'Importing…' : 'Import & Clean Ads'}
                      </button>
                    </div>
                  </>
                )}
              </>
            ) : (
              <>
                <div className="field">
                  <span>အခန်းခေါင်းစဉ် (Optional)</span>
                  <input value={importTitle} onChange={e => setImportTitle(e.target.value)} placeholder="မထည့်ရင် အလိုအလျောက် သတ်မှတ်မည်" />
                </div>
                <div className="field">
                  <span>မူရင်းစာသား</span>
                  <textarea rows={10} value={importText} onChange={e => setImportText(e.target.value)} placeholder="မူရင်းအခန်းကို ဒီမှာ Paste ထည့်ပါ..." />
                </div>
                <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
                  <button type="button" className="btn-secondary" onClick={() => setImportMode(null)}>ပိတ်မည်</button>
                  <button type="button" className="btn" disabled={importing} onClick={() => void runTextImport()}>
                    {importing ? 'Importing…' : 'Import & Clean Ads'}
                  </button>
                </div>
              </>
            )}
          </div>
        </div>
      )}

      {batchOpen && (
        <div className="modal-backdrop" onClick={() => { if (!batchRunning) setBatchOpen(false) }}>
          <div className="modal-box" onClick={e => e.stopPropagation()}>
            <h2 style={{ margin: 0, fontSize: 17 }}>Batch Translate Queue (Auto-Glossary + Auto-QA)</h2>
            <div className="field">
              <span>AI Provider / Model / Effort ရွေးချယ်ရန်</span>
              {renderAiModelControls(true)}
            </div>
            <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 10 }}>
              <div className="field">
                <span>From Chapter</span>
                <input type="number" min={1} value={batchFrom} onChange={e => setBatchFrom(e.target.value)} disabled={batchRunning} />
              </div>
              <div className="field">
                <span>To Chapter</span>
                <input type="number" min={1} value={batchTo} onChange={e => setBatchTo(e.target.value)} disabled={batchRunning} />
              </div>
            </div>
            <label style={{ display: 'flex', alignItems: 'center', gap: 8, fontSize: 13 }}>
              <input type="checkbox" checked={batchAutoGlossary} onChange={e => setBatchAutoGlossary(e.target.checked)} disabled={batchRunning} />
              အခန်းတိုင်းပြီးတာနဲ့ Auto Glossary + Summary ထည့်ပြီး နောက်အခန်းမှာ တန်းသုံးမည်
            </label>
            <label style={{ display: 'flex', alignItems: 'center', gap: 8, fontSize: 13 }}>
              <input type="checkbox" checked={batchAutoQaFix} onChange={e => setBatchAutoQaFix(e.target.checked)} disabled={batchRunning} />
              English/CJK ကျန်နေရင် အဲဒီစာပိုဒ်ကို Auto ပြန်ပြင်မည်
            </label>
            <label style={{ display: 'flex', alignItems: 'center', gap: 8, fontSize: 13 }}>
              <input type="checkbox" checked={batchSkipTranslated} onChange={e => setBatchSkipTranslated(e.target.checked)} disabled={batchRunning} />
              ဘာသာပြန်ပြီးသား အခန်းများကို ကျော်သွားမည်
            </label>

            {batchProgress.total > 0 && (
              <div className="card" style={{ padding: 10, background: 'var(--bg)' }}>
                <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: 12, marginBottom: 6 }}>
                  <span>{batchProgress.current || 'Ready'}</span>
                  <strong>{batchProgress.done} / {batchProgress.total}</strong>
                </div>
                <progress value={batchProgress.done} max={batchProgress.total} style={{ width: '100%', height: 8, accentColor: 'var(--gold)' }} />
              </div>
            )}

            {batchLogs.length > 0 && (
              <div style={{ maxHeight: 160, overflow: 'auto', padding: 10, borderRadius: 8, background: 'var(--bg)', border: '1px solid var(--border)', fontSize: 12, display: 'flex', flexDirection: 'column', gap: 4 }}>
                {batchLogs.map((l, i) => <div key={i}>{l}</div>)}
              </div>
            )}

            <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
              {!batchRunning ? (
                <>
                  <button type="button" className="btn-secondary" onClick={() => setBatchOpen(false)}>ပိတ်မည်</button>
                  <button type="button" className="btn" onClick={() => void startBatchTranslate()}>
                    <Play size={14} /> Start Batch
                  </button>
                </>
              ) : (
                <>
                  <button
                    type="button"
                    className="btn-secondary"
                    onClick={() => {
                      const next = !batchPaused
                      batchPauseRef.current = next
                      setBatchPaused(next)
                    }}
                  >
                    {batchPaused ? <><Play size={14} /> Resume</> : <><Pause size={14} /> Pause</>}
                  </button>
                  <button
                    type="button"
                    className="btn-danger"
                    onClick={() => {
                      batchStopRef.current = true
                      batchPauseRef.current = false
                    }}
                  >
                    <Square size={13} /> Stop
                  </button>
                </>
              )}
            </div>
          </div>
        </div>
      )}

      {replaceOpen && (
        <div className="modal-backdrop" onClick={() => setReplaceOpen(false)}>
          <div className="modal-box" onClick={e => e.stopPropagation()}>
            <h2 style={{ margin: 0, fontSize: 17 }}>အခန်းအားလုံးတွင် စာလုံးရှာဖွေပြောင်းလဲရန် (Find & Replace All)</h2>
            <p style={{ margin: 0, fontSize: 12, color: 'var(--muted)' }}>
              Batch ပြီးမှ ဇာတ်ကောင်နာမည် သို့မဟုတ် သိုင်းအဆင့်တစ်ခုခု ပြင်ချင်ရင် အခန်းအားလုံးမှာ တစ်ပြိုင်တည်း ပြောင်းပေးပါမယ်။
            </p>
            <div className="field">
              <span>ရှာမည့်စာလုံး (Find)</span>
              <input value={findText} onChange={e => setFindText(e.target.value)} placeholder="ဥပမာ - လင်းဖုန်း" />
            </div>
            <div className="field">
              <span>အစားထိုးမည့်စာလုံး (Replace with)</span>
              <input value={replaceText} onChange={e => setReplaceText(e.target.value)} placeholder="ဥပမာ - လင်ဖုန်း" />
            </div>
            <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
              <button type="button" className="btn-secondary" onClick={() => setReplaceOpen(false)}>ပိတ်မည်</button>
              <button type="button" className="btn" onClick={() => void runReplaceAll()}>Replace in All Chapters</button>
            </div>
          </div>
        </div>
      )}
    </>
  )
}

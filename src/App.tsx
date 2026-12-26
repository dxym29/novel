import { useEffect, useState } from 'react'
import { BookOpen, Cpu, Library, Plus, Settings, Sparkles, Trash2 } from 'lucide-react'
import { api } from './lib/api'
import type { Book, StyleProfile } from './types/studio'
import { AiSettingsView } from './components/AiSettingsView'
import { GlobalSettingsView } from './components/GlobalSettingsView'
import { StyleProfilesView } from './components/StyleProfilesView'
import { BookWorkspace } from './components/BookWorkspace'

type Tab = 'library' | 'styles' | 'ai' | 'settings'

export default function App() {
  const [tab, setTab] = useState<Tab>('library')
  const [books, setBooks] = useState<Book[]>([])
  const [profiles, setProfiles] = useState<StyleProfile[]>([])
  const [activeBookId, setActiveBookId] = useState<string | null>(null)
  const [toast, setToast] = useState('')

  const [newBookOpen, setNewBookOpen] = useState(false)
  const [bookTitle, setBookTitle] = useState('')
  const [bookOriginal, setBookOriginal] = useState('')
  const [bookAuthor, setBookAuthor] = useState('')
  const [bookProfileIds, setBookProfileIds] = useState<string[]>([])
  const [bookRules, setBookRules] = useState('')

  function notify(msg: string) {
    setToast(msg)
    window.setTimeout(() => setToast(cur => (cur === msg ? '' : cur)), 3800)
  }

  async function refreshAll() {
    const [b, p] = await Promise.all([api.listBooks(), api.listStyleProfiles()])
    setBooks(b)
    setProfiles(p)
  }

  useEffect(() => {
    void refreshAll()
  }, [])

  function toggleProfileSelection(id: string) {
    setBookProfileIds(prev => (prev.includes(id) ? prev.filter(x => x !== id) : [...prev, id]))
  }

  async function createBook() {
    if (!bookTitle.trim()) return notify('စာအုပ်အမည် ထည့်ပါ။')
    const saved = await api.saveBook({
      id: null,
      title: bookTitle,
      originalTitle: bookOriginal,
      author: bookAuthor,
      sourceType: 'text',
      sourceUrl: '',
      styleProfileIds: bookProfileIds,
      customRules: bookRules,
      allowlist: [],
      rollingSummary: '',
    })
    setNewBookOpen(false)
    setBookTitle('')
    setBookOriginal('')
    setBookAuthor('')
    setBookProfileIds([])
    setBookRules('')
    await refreshAll()
    setActiveBookId(saved.id)
    notify(`"${saved.title}" ဖန်တီးပြီးပါပြီ။`)
  }

  async function removeBook(id: string, title: string) {
    if (!window.confirm(`"${title}" နှင့် အခန်း/Glossary အားလုံးကို ဖျက်မလား?`)) return
    await api.deleteBook(id)
    if (activeBookId === id) setActiveBookId(null)
    await refreshAll()
    notify('စာအုပ်ဖျက်ပြီးပါပြီ။')
  }

  const activeBook = books.find(b => b.id === activeBookId) ?? null

  return (
    <div className="studio-shell">
      <aside className="studio-sidebar">
        <div className="studio-brand">
          <BookOpen size={22} color="var(--gold)" />
          <div>
            <strong>Translator Studio</strong>
            <small>SQLite · Tauri 2</small>
          </div>
        </div>

        <button
          type="button"
          className={`nav-btn ${tab === 'library' && !activeBook ? 'active' : ''}`}
          onClick={() => { setActiveBookId(null); setTab('library') }}
        >
          <Library size={16} /> စာအုပ်စင် (Books)
        </button>
        <button
          type="button"
          className={`nav-btn ${tab === 'styles' && !activeBook ? 'active' : ''}`}
          onClick={() => { setActiveBookId(null); setTab('styles') }}
        >
          <Sparkles size={16} /> Genre Styles
        </button>
        <button
          type="button"
          className={`nav-btn ${tab === 'ai' && !activeBook ? 'active' : ''}`}
          onClick={() => { setActiveBookId(null); setTab('ai') }}
        >
          <Cpu size={16} /> AI Engine
        </button>
        <button
          type="button"
          className={`nav-btn ${tab === 'settings' && !activeBook ? 'active' : ''}`}
          onClick={() => { setActiveBookId(null); setTab('settings') }}
        >
          <Settings size={16} /> Global Rules & Ads
        </button>
      </aside>

      <main className={`studio-main ${activeBook ? 'workspace-mode' : ''}`}>
        {activeBook ? (
          <BookWorkspace
            book={activeBook}
            profiles={profiles}
            onBack={() => setActiveBookId(null)}
            onNotify={notify}
            onBookUpdated={() => void refreshAll()}
          />
        ) : tab === 'styles' ? (
          <StyleProfilesView onNotify={notify} />
        ) : tab === 'ai' ? (
          <AiSettingsView onNotify={notify} />
        ) : tab === 'settings' ? (
          <GlobalSettingsView onNotify={notify} />
        ) : (
          <div>
            <div className="page-header">
              <div>
                <h1>စာအုပ်စင် (Books Library)</h1>
                <p>Link / EPUB / Text ဝတ္ထုများကို Genre Style + Per-Book Glossary ဖြင့် စနစ်တကျ ဘာသာပြန်ပါ</p>
              </div>
              <button type="button" className="btn" onClick={() => setNewBookOpen(true)}>
                <Plus size={15} /> စာအုပ်အသစ်
              </button>
            </div>

            {books.length === 0 ? (
              <div className="card" style={{ textAlign: 'center', padding: 40, color: 'var(--muted)' }}>
                <p style={{ marginBottom: 14 }}>စာအုပ်မရှိသေးပါ။ “စာအုပ်အသစ်” နှိပ်ပြီး Genre Style ရွေး၍ စတင်ပါ။</p>
                <button type="button" className="btn" onClick={() => setNewBookOpen(true)}>
                  <Plus size={15} /> ပထမဆုံး စာအုပ်ဖန်တီးမည်
                </button>
              </div>
            ) : (
              <div className="card-grid">
                {books.map(book => {
                  const pNames = profiles.filter(p => book.styleProfileIds.includes(p.id)).map(p => p.name)
                  return (
                    <div key={book.id} className="card" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
                      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'start', gap: 8 }}>
                        <div>
                          <strong style={{ fontSize: 16, display: 'block' }}>{book.title}</strong>
                          {book.author && <small style={{ color: 'var(--muted)' }}>{book.author}</small>}
                        </div>
                        <button
                          type="button"
                          onClick={() => void removeBook(book.id, book.title)}
                          style={{ background: 'transparent', border: 0, color: 'var(--muted)', cursor: 'pointer' }}
                          aria-label="Delete book"
                        >
                          <Trash2 size={15} />
                        </button>
                      </div>
                      <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6 }}>
                        {pNames.map(n => <span key={n} className="pill">{n}</span>)}
                      </div>
                      <div style={{ fontSize: 12, color: 'var(--muted)' }}>
                        အခန်း {book.translatedCount} / {book.chapterCount} · Glossary {book.glossaryCount}
                      </div>
                      <button type="button" className="btn-secondary" onClick={() => setActiveBookId(book.id)}>
                        <BookOpen size={14} /> ဖွင့်မည်
                      </button>
                    </div>
                  )
                })}
              </div>
            )}
          </div>
        )}
      </main>

      {newBookOpen && (
        <div className="modal-backdrop" onClick={() => setNewBookOpen(false)}>
          <div className="modal-box" onClick={e => e.stopPropagation()}>
            <h2 style={{ margin: 0, fontSize: 17 }}>စာအုပ်အသစ် ဖန်တီးရန်</h2>
            <div className="field">
              <span>စာအုပ်အမည် (မြန်မာ)</span>
              <input value={bookTitle} onChange={e => setBookTitle(e.target.value)} placeholder="ဥပမာ - ထာဝရသိုင်းနတ်ဘုရား" />
            </div>
            <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 10 }}>
              <div className="field">
                <span>မူရင်းအမည် (Optional)</span>
                <input value={bookOriginal} onChange={e => setBookOriginal(e.target.value)} />
              </div>
              <div className="field">
                <span>စာရေးသူ (Optional)</span>
                <input value={bookAuthor} onChange={e => setBookAuthor(e.target.value)} />
              </div>
            </div>
            <div className="field">
              <span>Genre Style Profiles ရွေးပါ (တစ်ခုထက်ပို၍ တွဲရွေးနိုင် — ဥပမာ Xianxia + BL)</span>
              <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8 }}>
                {profiles.map(p => {
                  const active = bookProfileIds.includes(p.id)
                  return (
                    <button
                      key={p.id}
                      type="button"
                      className={active ? 'btn' : 'btn-secondary'}
                      onClick={() => toggleProfileSelection(p.id)}
                    >
                      {p.name}
                    </button>
                  )
                })}
              </div>
            </div>
            <div className="field">
              <span>စာအုပ်အလိုက် အထူးညွှန်ကြားချက် (Optional)</span>
              <textarea rows={3} value={bookRules} onChange={e => setBookRules(e.target.value)} placeholder="ဥပမာ - MC က အေးစက်ပြီး စကားနည်းသည်..." />
            </div>
            <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
              <button type="button" className="btn-secondary" onClick={() => setNewBookOpen(false)}>ပိတ်မည်</button>
              <button type="button" className="btn" onClick={() => void createBook()}>ဖန်တီးမည်</button>
            </div>
          </div>
        </div>
      )}

      {toast && <div className="status-toast">{toast}</div>}
    </div>
  )
}

import { useEffect, useState } from 'react'
import { DatabaseBackup, Plus, RotateCcw, Save, Trash2 } from 'lucide-react'
import { api } from '../lib/api'
import type { AppSettings } from '../types/studio'

export function GlobalSettingsView({ onNotify }: { onNotify: (msg: string) => void }) {
  const [settings, setSettings] = useState<AppSettings | null>(null)
  const [allowlistInput, setAllowlistInput] = useState('')
  const [newJunk, setNewJunk] = useState('')
  const [saving, setSaving] = useState(false)

  useEffect(() => {
    void api.getSettings().then(data => {
      setSettings(data)
      setAllowlistInput(data.defaultAllowlist.join(', '))
    })
  }, [])

  if (!settings) return <p style={{ color: 'var(--muted)' }}>Loading settings…</p>

  async function save() {
    if (!settings) return
    setSaving(true)
    try {
      const updated = await api.updateSettings({
        ...settings,
        defaultAllowlist: allowlistInput
          .split(',')
          .map(s => s.trim())
          .filter(Boolean),
      })
      setSettings(updated)
      onNotify('Global Rules နှင့် Filter များ သိမ်းပြီးပါပြီ။')
    } catch (e) {
      onNotify(String(e))
    } finally {
      setSaving(false)
    }
  }

  function addJunk() {
    if (!settings || !newJunk.trim()) return
    setSettings({
      ...settings,
      customJunkPatterns: [...settings.customJunkPatterns, newJunk.trim()],
    })
    setNewJunk('')
  }

  function removeJunk(index: number) {
    if (!settings) return
    setSettings({
      ...settings,
      customJunkPatterns: settings.customJunkPatterns.filter((_, i) => i !== index),
    })
  }

  return (
    <div style={{ maxWidth: 860, display: 'flex', flexDirection: 'column', gap: 16 }}>
      <div className="page-header">
        <div>
          <h1>Global Rules & Filters</h1>
          <p>စာအုပ်အားလုံးအတွက် အခြေခံဘာသာပြန်စည်းကမ်း၊ English Allowlist နှင့် ကြော်ငြာစာသား Blocklist</p>
        </div>
        <div style={{ display: 'flex', gap: 8 }}>
          <button
            type="button"
            className="btn-secondary"
            onClick={async () => {
              try {
                const path = await api.pickAndBackupDb()
                if (path) onNotify(`SQLite Backup သိမ်းပြီးပါပြီ: ${path}`)
              } catch (e) {
                onNotify(String(e))
              }
            }}
          >
            <DatabaseBackup size={15} /> Backup DB
          </button>
          <button
            type="button"
            className="btn-secondary"
            onClick={async () => {
              if (!window.confirm('Backup ဖိုင်ထဲက data တွေနဲ့ လက်ရှိ data ကို အစားထိုး Restore လုပ်မလား?')) return
              try {
                const path = await api.pickAndRestoreDb()
                if (path) {
                  onNotify('Database Restore ပြီးပါပြီ — ပြန်ဖွင့်နေပါသည်…')
                  window.setTimeout(() => window.location.reload(), 600)
                }
              } catch (e) {
                onNotify(String(e))
              }
            }}
          >
            <RotateCcw size={15} /> Restore DB
          </button>
          <button className="btn" onClick={() => void save()} disabled={saving}>
            <Save size={15} /> {saving ? 'Saving…' : 'Save'}
          </button>
        </div>
      </div>

      <section className="card field">
        <span>Global Translation Rules (တစ်ဆိုက်လုံးအတွက် အခြေခံစည်းကမ်း)</span>
        <textarea
          rows={9}
          value={settings.globalRules}
          onChange={e => setSettings({ ...settings, globalRules: e.target.value })}
        />
      </section>

      <section className="card field">
        <span>Default English Allowlist (ကော်မာခံ၍ ရေးပါ — QA scanner က ချန်ထားပေးမည့် စာလုံးများ)</span>
        <input
          value={allowlistInput}
          onChange={e => setAllowlistInput(e.target.value)}
          placeholder="HP, MP, XP, Lv, VIP, OK"
        />
      </section>

      <section className="card" style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
        <div className="field">
          <span>Custom Ad / Watermark Junk Blocklist (Link / EPUB ဆွဲတိုင်း အလိုအလျောက် ဖျက်ပေးမည့် စာကြောင်းများ)</span>
          <div style={{ display: 'flex', gap: 8 }}>
            <input
              value={newJunk}
              onChange={e => setNewJunk(e.target.value)}
              placeholder="ဥပမာ - Read more at example.com"
              onKeyDown={e => { if (e.key === 'Enter') { e.preventDefault(); addJunk() } }}
            />
            <button type="button" className="btn-secondary" onClick={addJunk}>
              <Plus size={15} /> ထည့်မည်
            </button>
          </div>
        </div>
        {settings.customJunkPatterns.length === 0 ? (
          <p style={{ margin: 0, color: 'var(--muted)', fontSize: 13 }}>
            Built-in Webnovel ad filter ပါပြီးသားဖြစ်ပါတယ်။ ထပ်တိုးချင်တဲ့ ကြော်ငြာစာကြောင်းတွေကို ဒီမှာ ထည့်နိုင်ပါတယ်။
          </p>
        ) : (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
            {settings.customJunkPatterns.map((pat, idx) => (
              <div
                key={`${pat}-${idx}`}
                style={{
                  display: 'flex',
                  alignItems: 'center',
                  justifyContent: 'space-between',
                  padding: '8px 10px',
                  borderRadius: 8,
                  background: 'var(--bg)',
                  border: '1px solid var(--border)',
                }}
              >
                <span style={{ fontSize: 13 }}>{pat}</span>
                <button type="button" className="btn-danger" onClick={() => removeJunk(idx)}>
                  <Trash2 size={13} /> ဖျက်
                </button>
              </div>
            ))}
          </div>
        )}
      </section>
    </div>
  )
}

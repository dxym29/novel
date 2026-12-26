import { useEffect, useState } from 'react'
import { Plus, Save, Sparkles, Trash2 } from 'lucide-react'
import { api } from '../lib/api'
import type { StyleProfile } from '../types/studio'

export function StyleProfilesView({ onNotify }: { onNotify: (msg: string) => void }) {
  const [profiles, setProfiles] = useState<StyleProfile[]>([])
  const [selectedId, setSelectedId] = useState<string | null>(null)
  const [name, setName] = useState('')
  const [tagsText, setTagsText] = useState('')
  const [rules, setRules] = useState('')
  const [pronounGuide, setPronounGuide] = useState('')
  const [sampleSource, setSampleSource] = useState('')
  const [sampleTarget, setSampleTarget] = useState('')
  const [sampleNote, setSampleNote] = useState('')

  async function reload(pickId?: string) {
    const list = await api.listStyleProfiles()
    setProfiles(list)
    const target = list.find(p => p.id === (pickId ?? selectedId)) ?? list[0] ?? null
    if (target) selectProfile(target)
  }

  useEffect(() => {
    void reload()
  }, [])

  function selectProfile(p: StyleProfile) {
    setSelectedId(p.id)
    setName(p.name)
    setTagsText(p.tags.join(', '))
    setRules(p.rules)
    setPronounGuide(p.pronounGuide)
  }

  function startNew() {
    setSelectedId(null)
    setName('')
    setTagsText('')
    setRules('')
    setPronounGuide('')
  }

  async function saveProfile() {
    if (!name.trim()) return onNotify('Profile အမည် ထည့်ပါ။')
    const saved = await api.saveStyleProfile({
      id: selectedId,
      name,
      tags: tagsText.split(',').map(t => t.trim()).filter(Boolean),
      rules,
      pronounGuide,
    })
    onNotify(`"${saved.name}" Style Profile သိမ်းပြီးပါပြီ။`)
    await reload(saved.id)
  }

  async function removeProfile(id: string) {
    if (!window.confirm('ဒီ Style Profile ကို ဖျက်မလား?')) return
    await api.deleteStyleProfile(id)
    onNotify('Style Profile ဖျက်ပြီးပါပြီ။')
    await reload()
  }

  async function addSample() {
    if (!selectedId || !sampleSource.trim() || !sampleTarget.trim()) {
      return onNotify('မူရင်းစာပိုဒ်နှင့် သင်ပြန်ထားသော မြန်မာစာပိုဒ် နှစ်ခုလုံး ထည့်ပါ။')
    }
    await api.addStyleSample({
      profileId: selectedId,
      sourceExcerpt: sampleSource,
      translatedExcerpt: sampleTarget,
      note: sampleNote,
    })
    setSampleSource('')
    setSampleTarget('')
    setSampleNote('')
    onNotify('Style Sample ထည့်ပြီးပါပြီ — နောက်အလားတူစာအုပ်များတွင် AI က ယူသုံးပါမည်။')
    await reload(selectedId)
  }

  async function removeSample(sampleId: string) {
    await api.deleteStyleSample(sampleId)
    onNotify('Sample ဖျက်ပြီးပါပြီ။')
    if (selectedId) await reload(selectedId)
  }

  const current = profiles.find(p => p.id === selectedId) ?? null

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
      <div className="page-header">
        <div>
          <h1>Genre Style Profiles & Style Memory</h1>
          <p>Xianxia / Drama / BL စသဖြင့် Genre အလိုက် ရေးဟန်နှင့် သင်ကိုယ်တိုင်ပြန်ထားသော နမူနာများကို မှတ်ထားပါ</p>
        </div>
        <button className="btn" onClick={startNew}>
          <Plus size={15} /> Profile အသစ်
        </button>
      </div>

      <div style={{ display: 'grid', gridTemplateColumns: '260px minmax(0, 1fr)', gap: 16, alignItems: 'start' }}>
        <div className="card" style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
          {profiles.map(p => (
            <button
              key={p.id}
              type="button"
              className={`chapter-item ${p.id === selectedId ? 'active' : ''}`}
              onClick={() => selectProfile(p)}
            >
              <strong style={{ fontSize: 13 }}>{p.name}</strong>
              <span style={{ fontSize: 11, color: 'var(--muted)' }}>
                {p.tags.join(' · ')} · Samples {p.samples.length}
              </span>
            </button>
          ))}
        </div>

        <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
          <div className="card" style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 12 }}>
              <div className="field">
                <span>Profile အမည်</span>
                <input value={name} onChange={e => setName(e.target.value)} placeholder="ဥပမာ - Xianxia / Cultivation" />
              </div>
              <div className="field">
                <span>Genre Tags (ကော်မာခံပါ)</span>
                <input value={tagsText} onChange={e => setTagsText(e.target.value)} placeholder="xianxia, cultivation, bl" />
              </div>
            </div>

            <div className="field">
              <span>Style Rules (ဒီ Genre အတွက် စာရေးဟန်နှင့် လေသံ)</span>
              <textarea rows={4} value={rules} onChange={e => setRules(e.target.value)} />
            </div>

            <div className="field">
              <span>Pronoun & Voice Guide (နာမ်စားနှင့် အခေါ်အဝေါ်လမ်းညွှန်)</span>
              <input value={pronounGuide} onChange={e => setPronounGuide(e.target.value)} />
            </div>

            <div style={{ display: 'flex', justifyContent: 'space-between', gap: 8 }}>
              <button type="button" className="btn" onClick={() => void saveProfile()}>
                <Save size={15} /> Save Profile
              </button>
              {selectedId && (
                <button type="button" className="btn-danger" onClick={() => void removeProfile(selectedId)}>
                  <Trash2 size={13} /> Delete Profile
                </button>
              )}
            </div>
          </div>

          {current && (
            <div className="card" style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
              <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                <Sparkles size={16} color="var(--gold)" />
                <strong>Few-Shot Style Samples ({current.samples.length}) — သင်ပြန်ထားတဲ့ လက်ရာနမူနာများ</strong>
              </div>
              <p style={{ margin: 0, fontSize: 12, color: 'var(--muted)' }}>
                ဒီ Profile ရွေးထားတဲ့ ဝတ္ထုအသစ်တိုင်းမှာ အပေါ်ဆုံး Sample ၂ ခုကို AI Prompt ထဲ အလိုအလျောက် ထည့်ပေးပါမယ်။
              </p>

              <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 10 }}>
                <div className="field">
                  <span>မူရင်းစာပိုဒ် (Source)</span>
                  <textarea rows={4} value={sampleSource} onChange={e => setSampleSource(e.target.value)} placeholder="မူရင်း ၁-၂ ပိုဒ် ထည့်ပါ..." />
                </div>
                <div className="field">
                  <span>သင်ပြန်ထားသော မြန်မာစာပိုဒ် (Target)</span>
                  <textarea rows={4} value={sampleTarget} onChange={e => setSampleTarget(e.target.value)} placeholder="သင့်လက်ရာ မြန်မာဘာသာပြန်..." />
                </div>
              </div>
              <div style={{ display: 'flex', gap: 8 }}>
                <input
                  style={{ flex: 1, padding: '8px 10px', borderRadius: 8, border: '1px solid var(--border)', background: 'var(--bg)' }}
                  value={sampleNote}
                  onChange={e => setSampleNote(e.target.value)}
                  placeholder="မှတ်ချက် (Optional — ဥပမာ တိုက်ပွဲခန်း / စကားပြောခန်း)"
                />
                <button type="button" className="btn-secondary" onClick={() => void addSample()}>
                  <Plus size={14} /> Sample ထည့်မည်
                </button>
              </div>

              {current.samples.map(s => (
                <div key={s.id} style={{ padding: 12, borderRadius: 10, background: 'var(--bg)', border: '1px solid var(--border)', display: 'flex', flexDirection: 'column', gap: 8 }}>
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                    <span className="pill">{s.note || 'Style Sample'}</span>
                    <button type="button" className="btn-danger" onClick={() => void removeSample(s.id)}>
                      <Trash2 size={12} /> ဖျက်
                    </button>
                  </div>
                  <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 10, fontSize: 13 }}>
                    <div style={{ whiteSpace: 'pre-wrap', color: 'var(--muted)' }}>{s.sourceExcerpt}</div>
                    <div style={{ whiteSpace: 'pre-wrap' }}>{s.translatedExcerpt}</div>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    </div>
  )
}

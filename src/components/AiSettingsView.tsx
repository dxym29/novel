import { useEffect, useState } from 'react'
import { CheckCircle2, Cpu, Eye, EyeOff, KeyRound, RefreshCw, Save, Terminal, XCircle } from 'lucide-react'
import { api } from '../lib/api'
import type { AiConfig, CliCheckResult, CliProviderStatus, ModelOption } from '../types/studio'

const API_PRESETS = [
  { label: 'Gemini API', protocol: 'gemini', baseUrl: 'https://generativelanguage.googleapis.com/v1beta', model: 'gemini-2.5-flash' },
  { label: 'OpenAI', protocol: 'openai_compatible', baseUrl: 'https://api.openai.com/v1', model: 'gpt-4o-mini' },
  { label: 'DeepSeek', protocol: 'openai_compatible', baseUrl: 'https://api.deepseek.com/v1', model: 'deepseek-chat' },
  { label: 'OpenRouter', protocol: 'openai_compatible', baseUrl: 'https://openrouter.ai/api/v1', model: 'google/gemini-2.5-flash' },
  { label: 'Anthropic', protocol: 'anthropic', baseUrl: 'https://api.anthropic.com/v1', model: 'claude-sonnet-4-20250514' },
] as const

export function AiSettingsView({ onNotify }: { onNotify: (msg: string) => void }) {
  const [config, setConfig] = useState<AiConfig | null>(null)
  const [providers, setProviders] = useState<CliProviderStatus[]>([])
  const [models, setModels] = useState<ModelOption[]>([])
  const [checks, setChecks] = useState<Record<string, CliCheckResult>>({})
  const [checkingId, setCheckingId] = useState<string | null>(null)
  const [showKey, setShowKey] = useState(false)
  const [saving, setSaving] = useState(false)

  async function refreshModels(cfg: AiConfig) {
    try {
      const list = await api.listAiModels({
        providerKind: cfg.providerKind,
        cliProvider: cfg.cliProvider,
        apiProtocol: cfg.apiProtocol,
      })
      setModels(list)
    } catch {
      setModels([])
    }
  }

  async function load() {
    const [cfg, list] = await Promise.all([api.getAiConfig(), api.listAiCliProviders()])
    setConfig(cfg)
    setProviders(list)
    await refreshModels(cfg)
  }

  useEffect(() => {
    void load()
  }, [])

  if (!config) return <p style={{ color: 'var(--muted)' }}>Loading AI engine settings…</p>

  async function save() {
    if (!config) return
    setSaving(true)
    try {
      const updated = await api.updateAiConfig(config)
      setConfig(updated)
      onNotify('AI Engine ဆက်တင် သိမ်းပြီးပါပြီ။')
    } catch (e) {
      onNotify(String(e))
    } finally {
      setSaving(false)
    }
  }

  async function checkCli(id: string) {
    setCheckingId(id)
    try {
      const res = await api.checkAiCliProvider(id)
      setChecks(prev => ({ ...prev, [id]: res }))
      onNotify(res.connected ? `${res.message} (${res.version})` : res.message)
    } catch (e) {
      onNotify(String(e))
    } finally {
      setCheckingId(null)
    }
  }

  return (
    <div style={{ maxWidth: 880, display: 'flex', flexDirection: 'column', gap: 16 }}>
      <div className="page-header">
        <div>
          <h1>AI Engine (CLI & Custom API)</h1>
          <p>Subscription CLI (API ဖိုးမကုန်) သို့မဟုတ် Gemini / OpenAI / DeepSeek / Claude API ရွေးချယ်အသုံးပြုပါ</p>
        </div>
        <button type="button" className="btn" onClick={() => void save()} disabled={saving}>
          <Save size={15} /> {saving ? 'Saving…' : 'Save'}
        </button>
      </div>

      <div style={{ display: 'flex', gap: 10 }}>
        <button
          type="button"
          className={config.providerKind === 'cli' ? 'btn' : 'btn-secondary'}
          onClick={() => setConfig({ ...config, providerKind: 'cli' })}
        >
          <Terminal size={15} /> Subscription CLI (Recommended)
        </button>
        <button
          type="button"
          className={config.providerKind === 'custom_api' ? 'btn' : 'btn-secondary'}
          onClick={() => setConfig({ ...config, providerKind: 'custom_api' })}
        >
          <KeyRound size={15} /> Custom API Key
        </button>
      </div>

      {config.providerKind === 'cli' ? (
        <section className="card" style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
              <Cpu size={16} color="var(--accent)" />
              <strong>Detected Subscription CLIs</strong>
            </div>
            <button type="button" className="btn-secondary" onClick={() => void api.listAiCliProviders().then(setProviders)}>
              <RefreshCw size={13} /> Refresh
            </button>
          </div>

          <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
            {providers.map(p => {
              const selected = config.cliProvider === p.id
              const check = checks[p.id]
              return (
                <div
                  key={p.id}
                  style={{
                    display: 'flex',
                    alignItems: 'center',
                    justifyContent: 'space-between',
                    gap: 12,
                    padding: '10px 12px',
                    borderRadius: 10,
                    background: selected ? 'var(--accent-soft)' : 'var(--bg)',
                    border: `1px solid ${selected ? 'var(--border-hover)' : 'var(--border)'}`,
                  }}
                >
                  <label style={{ display: 'flex', alignItems: 'center', gap: 10, cursor: 'pointer', flex: 1 }}>
                    <input
                      type="radio"
                      name="cli-provider"
                      checked={selected}
                      onChange={() => {
                        const next = { ...config, cliProvider: p.id, cliModel: p.id === 'agy' ? 'gemini-4-hydrogen' : '' }
                        setConfig(next)
                        void refreshModels(next)
                      }}
                    />
                    <div>
                      <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                        <strong>{p.label}</strong>
                        {p.available ? (
                          <span className="pill ok"><CheckCircle2 size={11} /> Found</span>
                        ) : (
                          <span className="pill warn"><XCircle size={11} /> Not found</span>
                        )}
                      </div>
                      <small style={{ color: 'var(--muted)', display: 'block' }}>
                        {check?.version
                          ? `${check.version}`
                          : p.binaryPath ?? `Requires: ${p.binaries.join(' or ')}`}
                      </small>
                    </div>
                  </label>
                  <button
                    type="button"
                    className="btn-secondary"
                    disabled={!p.available || checkingId === p.id}
                    onClick={() => void checkCli(p.id)}
                  >
                    {checkingId === p.id ? 'Checking…' : 'Check'}
                  </button>
                </div>
              )
            })}
          </div>

          <div style={{ display: 'grid', gridTemplateColumns: '1fr 220px auto', gap: 10, alignItems: 'end' }}>
            <div className="field">
              <span>AI Model</span>
              <select
                value={config.cliModel}
                onChange={e => setConfig({ ...config, cliModel: e.target.value })}
              >
                <option value="">Default ({config.cliProvider})</option>
                {models.map(m => (
                  <option key={m.id} value={m.id}>{m.label}</option>
                ))}
              </select>
            </div>
            <div className="field">
              <span>Effort</span>
              <select
                value={config.cliEffort || 'low'}
                onChange={e => setConfig({ ...config, cliEffort: e.target.value })}
              >
                <option value="low">Low (Fast)</option>
                <option value="medium">Medium (Balanced)</option>
                <option value="high">High (Deep)</option>
              </select>
            </div>
            <button type="button" className="btn-secondary" onClick={() => void refreshModels(config)} title="Refresh models">
              <RefreshCw size={14} /> Refresh
            </button>
          </div>
        </section>
      ) : (
        <section className="card" style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
          <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8 }}>
            {API_PRESETS.map(preset => (
              <button
                key={preset.label}
                type="button"
                className="btn-secondary"
                onClick={() =>
                  setConfig({
                    ...config,
                    apiProtocol: preset.protocol,
                    apiBaseUrl: preset.baseUrl,
                    apiModel: preset.model,
                  })
                }
              >
                {preset.label}
              </button>
            ))}
          </div>

          <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 12 }}>
            <div className="field">
              <span>API Protocol</span>
              <select
                value={config.apiProtocol}
                onChange={e => setConfig({ ...config, apiProtocol: e.target.value })}
              >
                <option value="gemini">Google Gemini</option>
                <option value="openai_compatible">OpenAI-Compatible (OpenAI / DeepSeek / OpenRouter)</option>
                <option value="anthropic">Anthropic Claude</option>
              </select>
            </div>
            <div className="field">
              <span>Model ID</span>
              <input
                value={config.apiModel}
                onChange={e => setConfig({ ...config, apiModel: e.target.value })}
                placeholder="gemini-2.5-flash"
              />
            </div>
          </div>

          <div className="field">
            <span>Base URL</span>
            <input
              value={config.apiBaseUrl}
              onChange={e => setConfig({ ...config, apiBaseUrl: e.target.value })}
              placeholder="https://generativelanguage.googleapis.com/v1beta"
            />
          </div>

          <div className="field">
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
              <span>API Key များ (Key အများကြီးရှိရင် `,` သို့မဟုတ် တစ်ကြောင်းတစ်ခု ထည့်ပါ — Quota ပြည့်ရင် auto ပြောင်းသုံးပေးမည်)</span>
              <span className="pill">
                Key {config.apiKey.split(/[,\n\r;]+/).map(s => s.trim()).filter(Boolean).length} ခု
              </span>
            </div>
            <div style={{ display: 'flex', gap: 8, alignItems: 'start' }}>
              {showKey ? (
                <textarea
                  rows={3}
                  value={config.apiKey}
                  onChange={e => setConfig({ ...config, apiKey: e.target.value })}
                  placeholder={'AIzaKey1, AIzaKey2\n(သို့မဟုတ် တစ်ကြောင်းတစ်ခု ထည့်ပါ)'}
                />
              ) : (
                <input
                  type="password"
                  value={config.apiKey}
                  onChange={e => setConfig({ ...config, apiKey: e.target.value })}
                  placeholder="AIzaKey1, AIzaKey2 (မျက်လုံး icon နှိပ်ပြီး ကြည့်/ထည့်နိုင်)"
                />
              )}
              <button type="button" className="btn-secondary" onClick={() => setShowKey(v => !v)} title="Show / Hide API keys">
                {showKey ? <EyeOff size={15} /> : <Eye size={15} />}
              </button>
            </div>
          </div>
        </section>
      )}
    </div>
  )
}

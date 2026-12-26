use crate::domain::models::{
    AiConfig, CliCheckResult, CliProviderStatus, GlossaryExtractResult, GlossaryTerm, ModelOption,
    QaFixResult, TranslateResult,
};
use crate::services::prompt_builder::build_translation_prompt;
use crate::services::qa::scan_translation;
use crate::storage::db::Database;
use serde_json::json;
use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

static NEXT_API_KEY_INDEX: AtomicUsize = AtomicUsize::new(0);

pub fn parse_api_keys(raw: &str) -> Vec<String> {
    raw.split(|c| c == ',' || c == '\n' || c == '\r' || c == ';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .collect()
}

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

struct CliSpec {
    id: &'static str,
    label: &'static str,
    binaries: &'static [&'static str],
}

const CLI_SPECS: &[CliSpec] = &[
    CliSpec {
        id: "claude_code",
        label: "Claude Code",
        binaries: &["claude"],
    },
    CliSpec {
        id: "codex",
        label: "Codex (ChatGPT)",
        binaries: &["codex"],
    },
    CliSpec {
        id: "agy",
        label: "Antigravity (agy)",
        binaries: &["agy"],
    },
    CliSpec {
        id: "qoder",
        label: "Qoder CLI",
        binaries: &["qodercli", "qoder"],
    },
    CliSpec {
        id: "opencode",
        label: "OpenCode",
        binaries: &["opencode"],
    },
];

fn search_directories() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let mut seen = HashSet::new();
    let mut push_dir = |p: PathBuf| {
        if p.is_dir() {
            let key = p.to_string_lossy().to_lowercase();
            if seen.insert(key) {
                dirs.push(p);
            }
        }
    };

    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            push_dir(dir);
        }
    }

    if let Ok(home) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) {
        let h = PathBuf::from(home);
        push_dir(h.join(".local").join("bin"));
        push_dir(h.join(".cargo").join("bin"));
        push_dir(h.join(".bun").join("bin"));
        push_dir(h.join(".npm-global").join("bin"));
    }

    #[cfg(windows)]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            push_dir(PathBuf::from(appdata).join("npm"));
        }
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let l = PathBuf::from(local);
            // Antigravity CLI (agy) installs its standalone executable here on Windows.
            // Include both common layouts so the app can detect it even when the
            // installer did not add the directory to the GUI app's inherited PATH.
            push_dir(l.join("agy").join("bin"));
            push_dir(l.join("Programs").join("agy").join("bin"));
            push_dir(l.join("Programs").join("Antigravity").join("bin"));
            push_dir(l.join("Programs").join("claude"));
            push_dir(l.join("Microsoft").join("WinGet").join("Links"));
        }
    }

    dirs
}

fn find_binary_in(dirs: &[PathBuf], name: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    let candidates = [
        format!("{name}.exe"),
        format!("{name}.cmd"),
        format!("{name}.bat"),
        name.to_string(),
    ];
    #[cfg(not(windows))]
    let candidates = [name.to_string()];

    for dir in dirs {
        for cand in &candidates {
            let full = dir.join(cand);
            if full.is_file() {
                return Some(full);
            }
        }
    }
    None
}

fn find_cli_binary(provider_id: &str) -> Option<(&'static CliSpec, PathBuf)> {
    let spec = CLI_SPECS.iter().find(|s| s.id == provider_id)?;
    let dirs = search_directories();
    for bin in spec.binaries {
        if let Some(found) = find_binary_in(&dirs, bin) {
            return Some((spec, found));
        }
    }
    None
}

fn build_cli_command(binary: &Path) -> Command {
    let mut cmd = Command::new(binary);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    if let Some(parent) = binary.parent() {
        let mut paths = vec![parent.to_path_buf()];
        paths.extend(search_directories());
        if let Ok(joined) = std::env::join_paths(paths) {
            cmd.env("PATH", joined);
        }
    }
    cmd
}

pub fn list_cli_providers() -> Vec<CliProviderStatus> {
    let dirs = search_directories();
    CLI_SPECS
        .iter()
        .map(|spec| {
            let found = spec.binaries.iter().find_map(|b| find_binary_in(&dirs, b));
            CliProviderStatus {
                id: spec.id.to_string(),
                label: spec.label.to_string(),
                binaries: spec.binaries.iter().map(|s| s.to_string()).collect(),
                available: found.is_some(),
                binary_path: found.map(|p| p.to_string_lossy().to_string()),
            }
        })
        .collect()
}

pub fn check_cli_provider(provider_id: &str) -> Result<CliCheckResult, String> {
    let Some((spec, binary)) = find_cli_binary(provider_id) else {
        return Ok(CliCheckResult {
            id: provider_id.to_string(),
            available: false,
            connected: false,
            version: String::new(),
            message: "CLI binary not found on this computer.".to_string(),
        });
    };

    let output = build_cli_command(&binary)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output();

    match output {
        Ok(out) if out.status.success() => {
            let raw = String::from_utf8_lossy(&out.stdout);
            let line = raw.lines().next().unwrap_or("").trim();
            let version: String = line.chars().take(120).collect();
            Ok(CliCheckResult {
                id: spec.id.to_string(),
                available: true,
                connected: true,
                version,
                message: format!("{} is ready.", spec.label),
            })
        }
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Ok(CliCheckResult {
                id: spec.id.to_string(),
                available: true,
                connected: false,
                version: String::new(),
                message: if err.is_empty() {
                    format!("{} exited with status {}", spec.label, out.status)
                } else {
                    err.chars().take(200).collect()
                },
            })
        }
        Err(e) => Ok(CliCheckResult {
            id: spec.id.to_string(),
            available: true,
            connected: false,
            version: String::new(),
            message: format!("Failed to run {}: {e}", spec.label),
        }),
    }
}

fn strip_effort_suffix(id: &str) -> (&str, bool) {
    for suffix in ["-xhigh", "-high", "-medium", "-low"] {
        if let Some(base) = id.strip_suffix(suffix) {
            return (base, true);
        }
    }
    (id, false)
}

fn strip_effort_label(label: &str) -> String {
    for suffix in [" (XHigh)", " (High)", " (Medium)", " (Low)"] {
        if let Some(base) = label.strip_suffix(suffix) {
            return base.to_string();
        }
    }
    label.to_string()
}

pub fn parse_agy_models_output(raw: &str) -> Vec<ModelOption> {
    let mut seen = HashSet::new();
    let mut options = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || !trimmed.contains('\t') {
            continue;
        }
        let mut parts = trimmed.splitn(2, '\t');
        let raw_id = parts.next().unwrap_or("").trim();
        let raw_label = parts.next().unwrap_or("").trim();
        if raw_id.is_empty() || raw_label.is_empty() {
            continue;
        }
        let (base_id, has_effort) = strip_effort_suffix(raw_id);
        if seen.insert(base_id.to_string()) {
            options.push(ModelOption {
                id: base_id.to_string(),
                label: strip_effort_label(raw_label),
                supports_effort: has_effort,
            });
        }
    }
    options
}

pub fn resolve_agy_model(base_model: &str, effort: &str) -> String {
    let m = base_model.trim();
    if m.is_empty() {
        return String::new();
    }
    if m.ends_with("-low") || m.ends_with("-medium") || m.ends_with("-high") || m.ends_with("-xhigh") {
        return m.to_string();
    }
    if m.starts_with("gemini-pro-orchestrator") {
        return m.to_string();
    }
    let e = match effort.trim().to_lowercase().as_str() {
        "high" => "high",
        "medium" => "medium",
        _ => "low",
    };
    format!("{m}-{e}")
}

pub fn parse_codex_models_output(raw: &str) -> Vec<ModelOption> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return Vec::new();
    };
    let Some(arr) = val.get("models").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let mut items: Vec<(i64, ModelOption)> = Vec::new();
    let mut seen = HashSet::new();
    for entry in arr {
        let visibility = entry.get("visibility").and_then(|v| v.as_str()).unwrap_or("list");
        if visibility == "hide" {
            continue;
        }
        let slug = entry.get("slug").and_then(|v| v.as_str()).unwrap_or("").trim();
        if slug.is_empty() || !seen.insert(slug.to_string()) {
            continue;
        }
        let label = entry
            .get("display_name")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(slug)
            .to_string();
        let priority = entry.get("priority").and_then(|v| v.as_i64()).unwrap_or(999);
        let supports_effort = entry
            .get("supported_reasoning_levels")
            .and_then(|v| v.as_array())
            .is_some_and(|a| !a.is_empty());
        items.push((
            priority,
            ModelOption {
                id: slug.to_string(),
                label,
                supports_effort,
            },
        ));
    }
    items.sort_by_key(|(priority, _)| *priority);
    items.into_iter().map(|(_, m)| m).collect()
}

pub fn list_available_models(config: &AiConfig) -> Vec<ModelOption> {
    if config.provider_kind == "custom_api" {
        return match config.api_protocol.as_str() {
            "gemini" => vec![
                ModelOption { id: "gemini-2.5-flash".into(), label: "Gemini 2.5 Flash".into(), supports_effort: false },
                ModelOption { id: "gemini-2.5-pro".into(), label: "Gemini 2.5 Pro".into(), supports_effort: false },
                ModelOption { id: "gemini-2.0-flash".into(), label: "Gemini 2.0 Flash".into(), supports_effort: false },
            ],
            "anthropic" => vec![
                ModelOption { id: "claude-sonnet-4-20250514".into(), label: "Claude Sonnet 4".into(), supports_effort: false },
                ModelOption { id: "claude-3-7-sonnet-latest".into(), label: "Claude 3.7 Sonnet".into(), supports_effort: false },
                ModelOption { id: "claude-3-5-haiku-latest".into(), label: "Claude 3.5 Haiku".into(), supports_effort: false },
            ],
            _ => vec![
                ModelOption { id: "gpt-4o-mini".into(), label: "GPT-4o Mini".into(), supports_effort: false },
                ModelOption { id: "gpt-4.1".into(), label: "GPT-4.1".into(), supports_effort: false },
                ModelOption { id: "deepseek-chat".into(), label: "DeepSeek Chat".into(), supports_effort: false },
            ],
        };
    }

    match config.cli_provider.as_str() {
        "agy" => {
            if let Some((_, bin)) = find_cli_binary("agy") {
                if let Ok(out) = build_cli_command(&bin)
                    .arg("models")
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .output()
                {
                    if out.status.success() {
                        let parsed = parse_agy_models_output(&String::from_utf8_lossy(&out.stdout));
                        if !parsed.is_empty() {
                            return parsed;
                        }
                    }
                }
            }
            vec![
                ModelOption { id: "gemini-4-hydrogen".into(), label: "Gemini Hydrogen".into(), supports_effort: true },
                ModelOption { id: "gemini-4-neon".into(), label: "Gemini Neon".into(), supports_effort: true },
                ModelOption { id: "gemini-4-carbon".into(), label: "Gemini Carbon".into(), supports_effort: true },
                ModelOption { id: "gemini-helium".into(), label: "Gemini Helium".into(), supports_effort: true },
                ModelOption { id: "claude-sonnet-5-5".into(), label: "Claude Sonnet 5.5".into(), supports_effort: true },
                ModelOption { id: "claude-opus-5-5".into(), label: "Claude Opus 5.5".into(), supports_effort: true },
            ]
        }
        "codex" => {
            if let Some((_, bin)) = find_cli_binary("codex") {
                for args in [&["debug", "models"][..], &["debug", "models", "--bundled"][..]] {
                    if let Ok(out) = build_cli_command(&bin)
                        .args(args)
                        .stdin(Stdio::null())
                        .stdout(Stdio::piped())
                        .stderr(Stdio::piped())
                        .output()
                    {
                        if out.status.success() {
                            let parsed = parse_codex_models_output(&String::from_utf8_lossy(&out.stdout));
                            if !parsed.is_empty() {
                                return parsed;
                            }
                        }
                    }
                }
            }
            vec![
                ModelOption { id: "gpt-5.4".into(), label: "GPT-5.4".into(), supports_effort: true },
                ModelOption { id: "gpt-5.3-codex".into(), label: "GPT-5.3 Codex".into(), supports_effort: true },
                ModelOption { id: "o4-mini".into(), label: "o4-mini".into(), supports_effort: true },
            ]
        }
        "claude_code" => vec![
            ModelOption { id: "sonnet".into(), label: "Claude Sonnet".into(), supports_effort: true },
            ModelOption { id: "opus".into(), label: "Claude Opus".into(), supports_effort: true },
            ModelOption { id: "haiku".into(), label: "Claude Haiku".into(), supports_effort: true },
        ],
        _ => Vec::new(),
    }
}

fn cli_args(provider_id: &str, model: &str, effort: &str) -> Vec<String> {
    let m = model.trim();
    let e = match effort.trim().to_lowercase().as_str() {
        "low" => "low",
        "medium" => "medium",
        "high" => "high",
        _ => "",
    };
    match provider_id {
        "claude_code" => {
            let mut a = vec!["-p".into(), "--output-format".into(), "text".into()];
            if !m.is_empty() {
                a.extend(["--model".into(), m.into()]);
            }
            if !e.is_empty() {
                a.extend(["--effort".into(), e.into()]);
            }
            a
        }
        "codex" => {
            let mut a = vec!["exec".into(), "--sandbox".into(), "read-only".into()];
            if !m.is_empty() {
                a.extend(["--model".into(), m.into()]);
            }
            if !e.is_empty() {
                a.extend(["--config".into(), format!("model_reasoning_effort=\"{e}\"")]);
            }
            a.push("-".into());
            a
        }
        "agy" => {
            let mut a = vec![
                "--output-format".into(),
                "text".into(),
                "--disable-slash-commands".into(),
            ];
            let resolved = resolve_agy_model(m, if e.is_empty() { "low" } else { e });
            if !resolved.is_empty() {
                a.extend(["--model".into(), resolved]);
            }
            a
        }
        "qoder" => {
            let mut a = vec!["-p".into(), "--permission-mode".into(), "dont_ask".into()];
            if !m.is_empty() {
                a.extend(["--model".into(), m.into()]);
            }
            if !e.is_empty() {
                a.extend(["--reasoning-effort".into(), e.into()]);
            }
            a
        }
        "opencode" => {
            let mut a = vec!["run".into()];
            if !m.is_empty() {
                a.extend(["--model".into(), m.into()]);
            }
            if !e.is_empty() {
                a.extend(["--variant".into(), e.into()]);
            }
            a
        }
        _ => Vec::new(),
    }
}

fn run_cli_prompt(provider_id: &str, model: &str, effort: &str, prompt: &str) -> Result<(String, String), String> {
    let (spec, binary) = find_cli_binary(provider_id)
        .ok_or_else(|| format!("Selected CLI '{provider_id}' is not installed or not found on PATH."))?;

    let work_dir = std::env::temp_dir().join(format!("nts-work-{}", uuid::Uuid::new_v4()));
    let _ = std::fs::create_dir_all(&work_dir);

    let mut args = cli_args(provider_id, model, effort);
    let mut use_stdin = true;
    if provider_id == "agy" {
        use_stdin = false;
        if prompt.len() <= 24_000 {
            args.push("--print".into());
            args.push(prompt.to_string());
        } else {
            let prompt_file = work_dir.join("prompt.txt");
            let _ = std::fs::write(&prompt_file, prompt);
            args.push("--print".into());
            args.push("Read prompt.txt in the current directory and follow every instruction inside it exactly. Output ONLY the final requested result with no extra commentary.".into());
        }
    }

    let mut cmd = build_cli_command(&binary);
    cmd.args(&args)
        .current_dir(&work_dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if use_stdin {
        cmd.stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start {}: {e}", spec.label))?;

    if use_stdin {
        if let Some(mut stdin) = child.stdin.take() {
            let bytes = prompt.as_bytes().to_vec();
            std::thread::spawn(move || {
                let _ = stdin.write_all(&bytes);
            });
        }
    }

    let timeout = Duration::from_secs(240);
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if started.elapsed() > timeout {
                    let _ = child.kill();
                    let _ = std::fs::remove_dir_all(&work_dir);
                    return Err(format!("{} timed out after 4 minutes.", spec.label));
                }
                std::thread::sleep(Duration::from_millis(120));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = std::fs::remove_dir_all(&work_dir);
                return Err(format!("Failed waiting for {}: {e}", spec.label));
            }
        }
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("Failed reading output from {}: {e}", spec.label))?;
    let _ = std::fs::remove_dir_all(&work_dir);

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let detail = if !stderr.is_empty() { stderr } else { stdout };
        return Err(format!(
            "{} failed ({}): {}",
            spec.label,
            output.status,
            detail.chars().take(400).collect::<String>()
        ));
    }

    let text = String::from_utf8_lossy(&output.stdout).to_string();
    let cleaned = strip_code_fences(&text);
    if cleaned.is_empty() {
        return Err(format!("{} returned empty output.", spec.label));
    }
    Ok((cleaned, spec.label.to_string()))
}

async fn run_custom_api_single(
    client: &reqwest::Client,
    config: &AiConfig,
    api_key: &str,
    prompt: &str,
) -> Result<(String, String), (u16, String)> {
    let model = config.api_model.trim();
    let base = config.api_base_url.trim().trim_end_matches('/');

    match config.api_protocol.as_str() {
        "gemini" => {
            let url = format!("{base}/models/{model}:generateContent?key={api_key}");
            let body = json!({
                "contents": [{ "role": "user", "parts": [{ "text": prompt }] }],
                "generationConfig": { "temperature": 0.4 }
            });
            let resp = client.post(&url).json(&body).send().await.map_err(|e| (0, format!("Gemini API error: {e}")))?;
            let status = resp.status();
            let data: serde_json::Value = resp.json().await.map_err(|e| (status.as_u16(), format!("Invalid Gemini JSON: {e}")))?;
            if !status.is_success() {
                let msg = data["error"]["message"].as_str().unwrap_or("Request failed");
                return Err((status.as_u16(), format!("Gemini HTTP {status}: {msg}")));
            }
            let text = data["candidates"][0]["content"]["parts"]
                .as_array()
                .map(|parts| parts.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join(""))
                .unwrap_or_default();
            let cleaned = strip_code_fences(&text);
            if cleaned.is_empty() {
                return Err((500, "Gemini returned an empty response.".to_string()));
            }
            Ok((cleaned, format!("Gemini ({model})")))
        }
        "anthropic" => {
            let url = format!("{base}/messages");
            let body = json!({
                "model": model,
                "max_tokens": 8192,
                "messages": [{ "role": "user", "content": prompt }]
            });
            let resp = client
                .post(&url)
                .header("x-api-key", api_key)
                .header("anthropic-version", "2023-06-01")
                .json(&body)
                .send()
                .await
                .map_err(|e| (0, format!("Anthropic API error: {e}")))?;
            let status = resp.status();
            let data: serde_json::Value = resp.json().await.map_err(|e| (status.as_u16(), format!("Invalid Anthropic JSON: {e}")))?;
            if !status.is_success() {
                let msg = data["error"]["message"].as_str().unwrap_or("Request failed");
                return Err((status.as_u16(), format!("Anthropic HTTP {status}: {msg}")));
            }
            let text = data["content"]
                .as_array()
                .map(|items| items.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join(""))
                .unwrap_or_default();
            let cleaned = strip_code_fences(&text);
            if cleaned.is_empty() {
                return Err((500, "Anthropic returned an empty response.".to_string()));
            }
            Ok((cleaned, format!("Anthropic ({model})")))
        }
        _ => {
            let url = format!("{base}/chat/completions");
            let body = json!({
                "model": model,
                "temperature": 0.4,
                "messages": [{ "role": "user", "content": prompt }]
            });
            let resp = client
                .post(&url)
                .bearer_auth(api_key)
                .json(&body)
                .send()
                .await
                .map_err(|e| (0, format!("API error: {e}")))?;
            let status = resp.status();
            let data: serde_json::Value = resp.json().await.map_err(|e| (status.as_u16(), format!("Invalid API JSON: {e}")))?;
            if !status.is_success() {
                let msg = data["error"]["message"].as_str().unwrap_or("Request failed");
                return Err((status.as_u16(), format!("API HTTP {status}: {msg}")));
            }
            let text = data["choices"][0]["message"]["content"].as_str().unwrap_or_default();
            let cleaned = strip_code_fences(text);
            if cleaned.is_empty() {
                return Err((500, "API returned an empty response.".to_string()));
            }
            Ok((cleaned, format!("API ({model})")))
        }
    }
}

async fn run_custom_api_prompt(config: &AiConfig, prompt: &str) -> Result<(String, String), String> {
    let keys = parse_api_keys(&config.api_key);
    let model = config.api_model.trim();
    if keys.is_empty() {
        return Err("Custom API key is empty. Please configure it in AI Engine settings.".to_string());
    }
    if model.is_empty() {
        return Err("Model ID is empty. Please configure it in AI Engine settings.".to_string());
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(180))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let start = NEXT_API_KEY_INDEX.fetch_add(1, Ordering::Relaxed) % keys.len();
    let mut last_error = String::new();

    for offset in 0..keys.len() {
        let idx = (start + offset) % keys.len();
        let key = &keys[idx];
        match run_custom_api_single(&client, config, key, prompt).await {
            Ok((text, label)) => {
                let suffix = if keys.len() > 1 {
                    format!("{label} #{}", idx + 1)
                } else {
                    label
                };
                return Ok((text, suffix));
            }
            Err((status, msg)) => {
                let retryable = status == 429 || status == 503 || status == 500 || status == 403 || msg.to_lowercase().contains("quota");
                last_error = format!("Key #{}: {msg}", idx + 1);
                if !retryable || offset + 1 == keys.len() {
                    break;
                }
            }
        }
    }
    Err(last_error)
}

async fn execute_prompt(config: &AiConfig, prompt: &str) -> Result<(String, String), String> {
    if config.provider_kind == "custom_api" {
        run_custom_api_prompt(config, prompt).await
    } else {
        let provider = config.cli_provider.clone();
        let model = config.cli_model.clone();
        let effort = config.cli_effort.clone();
        let prompt_owned = prompt.to_string();
        tauri::async_runtime::spawn_blocking(move || run_cli_prompt(&provider, &model, &effort, &prompt_owned))
            .await
            .map_err(|e| format!("Worker thread error: {e}"))?
    }
}

pub fn strip_code_fences(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with("```") && trimmed.ends_with("```") {
        let mut lines = trimmed.lines();
        let _ = lines.next();
        let mut inner: Vec<&str> = lines.collect();
        if inner.last().is_some_and(|l| l.trim() == "```") {
            inner.pop();
        }
        return inner.join("\n").trim().to_string();
    }
    trimmed.to_string()
}

pub async fn translate_chapter(db: &Database, chapter_id: &str) -> Result<TranslateResult, String> {
    let config = db.get_ai_config()?;
    let chapter = db.get_chapter(chapter_id)?;
    let built = build_translation_prompt(db, chapter_id)?;
    let (translated, provider_label) = execute_prompt(&config, &built.prompt).await?;
    let next_status = if chapter.status == "draft" { "translated" } else { &chapter.status };
    let updated = db.update_chapter(chapter_id, &chapter.title, &chapter.source_text, &translated, next_status)?;

    Ok(TranslateResult {
        chapter: updated,
        matched_glossary_count: built.matched_glossary_count,
        matched_sample_count: built.matched_sample_count,
        provider_label,
    })
}

pub async fn fix_chapter_qa(db: &Database, chapter_id: &str) -> Result<QaFixResult, String> {
    let config = db.get_ai_config()?;
    let settings = db.get_settings()?;
    let chapter = db.get_chapter(chapter_id)?;
    let book = db.get_book(&chapter.book_id)?;

    let mut allowlist = settings.default_allowlist;
    allowlist.extend(book.allowlist);

    let mut paragraphs: Vec<String> = chapter
        .translated_text
        .split("\n\n")
        .map(ToString::to_string)
        .collect();

    let dirty_indices: Vec<usize> = paragraphs
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            let qa = scan_translation(p, &allowlist);
            if qa.english_count > 0 || qa.cjk_count > 0 {
                Some(i)
            } else {
                None
            }
        })
        .collect();

    if dirty_indices.is_empty() {
        return Ok(QaFixResult {
            chapter,
            fixed_paragraphs: 0,
        });
    }

    let mut prompt = format!(
        "Rewrite ONLY the following Burmese novel paragraphs so they are 100% natural Burmese with NO untranslated English words, NO parenthetical English glosses, and NO Chinese/CJK characters.\nAllowed tokens (only these may stay in English): {}\n\nReturn ONLY a JSON array of strings with the exact same length ({}) in the same order. No markdown, no explanation.\n\nParagraphs:\n",
        if allowlist.is_empty() { "None".to_string() } else { allowlist.join(", ") },
        dirty_indices.len()
    );
    let dirty_values: Vec<&str> = dirty_indices.iter().map(|&i| paragraphs[i].as_str()).collect();
    prompt.push_str(&serde_json::to_string_pretty(&dirty_values).unwrap_or_default());

    let (raw_response, _) = execute_prompt(&config, &prompt).await?;
    let fixed: Vec<String> = serde_json::from_str(&raw_response).map_err(|_| {
        "AI did not return a valid JSON array for QA fix. Please retry.".to_string()
    })?;
    if fixed.len() != dirty_indices.len() {
        return Err(format!(
            "Expected {} fixed paragraphs, got {}. Please retry.",
            dirty_indices.len(),
            fixed.len()
        ));
    }

    for (&idx, replacement) in dirty_indices.iter().zip(fixed.into_iter()) {
        paragraphs[idx] = replacement.trim().to_string();
    }
    let merged = paragraphs.join("\n\n");
    let updated = db.update_chapter(chapter_id, &chapter.title, &chapter.source_text, &merged, &chapter.status)?;

    Ok(QaFixResult {
        chapter: updated,
        fixed_paragraphs: dirty_indices.len(),
    })
}

#[derive(serde::Deserialize)]
struct ExtractedPayload {
    #[serde(default)]
    terms: Vec<ExtractedTerm>,
    #[serde(default)]
    summary: String,
}

#[derive(serde::Deserialize)]
struct ExtractedTerm {
    category: String,
    original: String,
    translation: String,
    #[serde(default)]
    gender: String,
    #[serde(default)]
    pronoun_self: String,
    #[serde(default)]
    pronoun_other: String,
    #[serde(default)]
    voice: String,
    #[serde(default)]
    note: String,
}

fn normalize_category(raw: &str) -> &'static str {
    match raw.trim().to_lowercase().as_str() {
        "character" | "characters" | "person" => "characters",
        "rank" | "ranks" | "cultivation" | "cultivation_rank" | "cultivation_ranks" | "realm" => "cultivation_ranks",
        "skill" | "skills" | "technique" | "martial" => "skills",
        "location" | "locations" | "place" => "locations",
        "organization" | "organizations" | "sect" | "clan" | "faction" => "organizations",
        "item" | "items" | "weapon" | "pill" | "artifact" => "items",
        _ => "other",
    }
}

pub async fn extract_glossary_from_chapter(
    db: &Database,
    chapter_id: &str,
    update_summary: bool,
) -> Result<GlossaryExtractResult, String> {
    let config = db.get_ai_config()?;
    let chapter = db.get_chapter(chapter_id)?;
    let book = db.get_book(&chapter.book_id)?;
    let existing = db.list_glossary(&book.id)?;
    let existing_list: Vec<String> = existing.iter().map(|t| t.original.clone()).collect();

    let prompt = format!(
        "Analyze the following novel chapter (source + Burmese translation if available) and extract ONLY NEW proper nouns/terms that are NOT already in the existing glossary.\n\
Categories allowed: characters, cultivation_ranks, skills, locations, organizations, items, other.\n\
Existing terms to SKIP (do not repeat): {}\n\n\
Return ONLY a valid JSON object (no markdown fences, no commentary) with this exact shape:\n\
{{\"terms\": [{{\"category\": \"characters\", \"original\": \"...\", \"translation\": \"...\", \"gender\": \"\", \"pronoun_self\": \"\", \"pronoun_other\": \"\", \"voice\": \"\", \"note\": \"\"}}], \"summary\": \"2-3 sentence Burmese rolling summary combining previous summary + this chapter\"}}\n\n\
Previous Summary: {}\n\n\
Source Chapter {} ({}):\n{}\n\n\
Burmese Translation:\n{}",
        if existing_list.is_empty() { "None".to_string() } else { existing_list.join(", ") },
        if book.rolling_summary.is_empty() { "None".to_string() } else { book.rolling_summary.clone() },
        chapter.chapter_no,
        chapter.title,
        chapter.source_text.chars().take(12000).collect::<String>(),
        chapter.translated_text.chars().take(12000).collect::<String>()
    );

    let (raw, _) = execute_prompt(&config, &prompt).await?;
    let parsed: ExtractedPayload = serde_json::from_str(&raw).map_err(|_| {
        "AI returned invalid JSON while extracting glossary. Please retry.".to_string()
    })?;

    let mut added_terms = Vec::new();
    for item in parsed.terms {
        if item.original.trim().is_empty() || item.translation.trim().is_empty() {
            continue;
        }
        let term = GlossaryTerm {
            id: String::new(),
            book_id: book.id.clone(),
            category: normalize_category(&item.category).to_string(),
            original: item.original,
            translation: item.translation,
            gender: item.gender,
            pronoun_self: item.pronoun_self,
            pronoun_other: item.pronoun_other,
            voice: item.voice,
            note: item.note,
            sort_order: 0,
            status: "auto".to_string(),
        };
        if let Some(inserted) = db.insert_auto_glossary_term(term)? {
            added_terms.push(inserted);
        }
    }

    let updated_summary = if update_summary && !parsed.summary.trim().is_empty() {
        db.update_book_summary(&book.id, &parsed.summary)?;
        Some(parsed.summary.trim().to_string())
    } else {
        None
    };

    Ok(GlossaryExtractResult {
        added_count: added_terms.len(),
        added_terms,
        updated_summary,
    })
}

pub async fn pre_scan_book_glossary(
    db: &Database,
    book_id: &str,
    max_chapters: usize,
) -> Result<GlossaryExtractResult, String> {
    let config = db.get_ai_config()?;
    let chapters = db.list_chapters_full(book_id)?;
    if chapters.is_empty() {
        return Err("No chapters imported yet to pre-scan.".to_string());
    }
    let existing = db.list_glossary(book_id)?;
    let existing_list: Vec<String> = existing.iter().map(|t| t.original.clone()).collect();

    let combined: String = chapters
        .into_iter()
        .take(max_chapters.clamp(1, 15))
        .map(|(no, title, src, _)| {
            format!(
                "--- Chapter {} ({}) ---\n{}",
                no,
                title,
                src.chars().take(3500).collect::<String>()
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n");

    let prompt = format!(
        "Pre-scan these opening chapters of a novel and extract the core glossary for Burmese translation: main characters (with suggested natural Burmese name, gender, pronouns, voice), cultivation/power ranks, key skills, sects/organizations, locations, and important items.\n\
Categories allowed: characters, cultivation_ranks, skills, locations, organizations, items, other.\n\
Existing terms to SKIP: {}\n\n\
Return ONLY a valid JSON object (no markdown fences, no commentary):\n\
{{\"terms\": [{{\"category\": \"characters\", \"original\": \"...\", \"translation\": \"...\", \"gender\": \"\", \"pronoun_self\": \"\", \"pronoun_other\": \"\", \"voice\": \"\", \"note\": \"\"}}], \"summary\": \"\"}}\n\n\
Chapters:\n{}",
        if existing_list.is_empty() { "None".to_string() } else { existing_list.join(", ") },
        combined
    );

    let (raw, _) = execute_prompt(&config, &prompt).await?;
    let parsed: ExtractedPayload = serde_json::from_str(&raw).map_err(|_| {
        "AI returned invalid JSON during pre-scan. Please retry.".to_string()
    })?;

    let mut added_terms = Vec::new();
    for item in parsed.terms {
        if item.original.trim().is_empty() || item.translation.trim().is_empty() {
            continue;
        }
        let term = GlossaryTerm {
            id: String::new(),
            book_id: book_id.to_string(),
            category: normalize_category(&item.category).to_string(),
            original: item.original,
            translation: item.translation,
            gender: item.gender,
            pronoun_self: item.pronoun_self,
            pronoun_other: item.pronoun_other,
            voice: item.voice,
            note: item.note,
            sort_order: 0,
            status: "auto".to_string(),
        };
        if let Some(inserted) = db.insert_auto_glossary_term(term)? {
            added_terms.push(inserted);
        }
    }

    Ok(GlossaryExtractResult {
        added_count: added_terms.len(),
        added_terms,
        updated_summary: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_markdown_fences_cleanly() {
        let fenced = "```markdown\nသူသည် ဓားကို ဆွဲထုတ်လိုက်သည်။\n```";
        assert_eq!(strip_code_fences(fenced), "သူသည် ဓားကို ဆွဲထုတ်လိုက်သည်။");
        assert_eq!(strip_code_fences("ရိုးရိုးစာသား"), "ရိုးရိုးစာသား");
    }

    #[test]
    fn parses_multiple_api_keys_from_commas_and_newlines() {
        let keys = parse_api_keys("key1, key2\n key3 ; , ");
        assert_eq!(keys, vec!["key1", "key2", "key3"]);
    }

    #[test]
    fn parses_and_resolves_agy_models_with_effort() {
        let sample = "Fetching available models...\ngemini-4-hydrogen-low\tGemini Hydrogen (Low)\ngemini-4-hydrogen-high\tGemini Hydrogen (High)\ngemini-pro-orchestrator\tOrchestrator (Carbon)\n";
        let models = parse_agy_models_output(sample);
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].id, "gemini-4-hydrogen");
        assert_eq!(models[0].label, "Gemini Hydrogen");
        assert!(models[0].supports_effort);
        assert_eq!(resolve_agy_model("gemini-4-hydrogen", "low"), "gemini-4-hydrogen-low");
        assert_eq!(resolve_agy_model("gemini-4-hydrogen", "high"), "gemini-4-hydrogen-high");
        assert_eq!(resolve_agy_model("gemini-pro-orchestrator", "high"), "gemini-pro-orchestrator");
    }

    #[test]
    fn parses_codex_debug_models_json() {
        let json = r#"{"models":[
            {"slug":"gpt-6.3-astra","display_name":"GPT-6.3-Astra","visibility":"list","priority":1,"supported_reasoning_levels":[{"effort":"low"}]},
            {"slug":"hidden-model","display_name":"Hidden","visibility":"hide","priority":0}
        ]}"#;
        let models = parse_codex_models_output(json);
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].id, "gpt-6.3-astra");
        assert_eq!(models[0].label, "GPT-6.3-Astra");
        assert!(models[0].supports_effort);
    }
}

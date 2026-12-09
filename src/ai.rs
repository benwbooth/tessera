//! AI for the input editor and the assistant sidebar: chat requests to any
//! OpenAI-compatible server (Ollama, llama.cpp, LM Studio, vLLM, LocalAI,
//! OpenAI/Codex, Gemini's OpenAI endpoint, OpenRouter, Groq, Mistral,
//! DeepSeek, xAI, ...) or Anthropic's Messages API (Claude), streamed.
//!
//! Models are named "provider-id/model" (e.g. "ollama/qwen3.5:4b"). Keys live
//! in the config folder's secrets.json (readable only by you), or are read
//! from an environment variable ("env:OPENAI_API_KEY").

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Provider {
    pub id: String,
    pub name: String,
    /// "openai" (any OpenAI-compatible server) or "anthropic".
    pub kind: String,
    pub base_url: String,
    /// Sent as reasoning_effort (e.g. "none" turns thinking off on Ollama);
    /// empty: not sent.
    pub reasoning_effort: String,
    /// Local servers: no key, cheap enough for checks as you type.
    pub local: bool,
}

/// Providers Tessera knows how to talk to, for the "Add provider" menu.
pub fn presets() -> Vec<Provider> {
    let p = |id: &str, name: &str, kind: &str, url: &str, local: bool, effort: &str| Provider {
        id: id.into(),
        name: name.into(),
        kind: kind.into(),
        base_url: url.into(),
        reasoning_effort: effort.into(),
        local,
    };
    vec![
        p("hearth", "Hearth AI hub", "openai", "", true, ""),
        p("ollama", "Ollama", "openai", "http://localhost:11434/v1", true, "none"),
        p("llamacpp", "llama.cpp server", "openai", "http://localhost:8080/v1", true, ""),
        p("lmstudio", "LM Studio", "openai", "http://localhost:1234/v1", true, ""),
        p("vllm", "vLLM", "openai", "http://localhost:8000/v1", true, ""),
        p("localai", "LocalAI", "openai", "http://localhost:8080/v1", true, ""),
        p("anthropic", "Claude (Anthropic)", "anthropic", "https://api.anthropic.com/v1", false, ""),
        p("openai", "OpenAI / Codex", "openai", "https://api.openai.com/v1", false, ""),
        p("gemini", "Gemini (Google)", "openai", "https://generativelanguage.googleapis.com/v1beta/openai", false, ""),
        p("openrouter", "OpenRouter", "openai", "https://openrouter.ai/api/v1", false, ""),
        p("groq", "Groq", "openai", "https://api.groq.com/openai/v1", false, ""),
        p("mistral", "Mistral", "openai", "https://api.mistral.ai/v1", false, ""),
        p("deepseek", "DeepSeek", "openai", "https://api.deepseek.com/v1", false, ""),
        p("xai", "xAI (Grok)", "openai", "https://api.x.ai/v1", false, ""),
        // Coding-agent CLIs, signed in on their own (base_url: the program).
        p("claude-code", "Claude Code (CLI)", "cli", "claude", false, ""),
        p("codex", "Codex (CLI)", "cli", "codex", false, ""),
        p("gemini-cli", "Gemini CLI", "cli", "gemini", false, ""),
        p("opencode", "OpenCode (CLI)", "cli", "opencode", false, ""),
    ]
}

// ---- keys ----------------------------------------------------------------------

fn secrets_file() -> PathBuf {
    crate::settings::config_dir().join("secrets.json")
}

fn secrets() -> serde_json::Map<String, Value> {
    std::fs::read_to_string(secrets_file())
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

/// Store a provider's key ("" removes it). The file is readable only by you.
pub fn set_key(provider: &str, key: &str) -> Result<(), String> {
    let mut s = secrets();
    if key.is_empty() {
        s.remove(provider);
    } else {
        s.insert(provider.to_string(), json!(key));
    }
    let path = secrets_file();
    let _ = std::fs::create_dir_all(path.parent().unwrap());
    std::fs::write(&path, serde_json::to_vec_pretty(&Value::Object(s)).unwrap()).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// The key for a provider: stored, "env:NAME", or the usual variable.
pub fn key(provider: &Provider) -> String {
    if provider.id == "hearth" {
        return hearth_hub().map(|h| h.token).unwrap_or_default();
    }
    let stored = secrets().get(&provider.id).and_then(|v| v.as_str()).unwrap_or("").to_string();
    if let Some(var) = stored.strip_prefix("env:") {
        return std::env::var(var).unwrap_or_default();
    }
    if !stored.is_empty() {
        return stored;
    }
    let var = match provider.id.as_str() {
        "anthropic" => "ANTHROPIC_API_KEY",
        "openai" => "OPENAI_API_KEY",
        "gemini" => "GEMINI_API_KEY",
        "openrouter" => "OPENROUTER_API_KEY",
        "groq" => "GROQ_API_KEY",
        "mistral" => "MISTRAL_API_KEY",
        "deepseek" => "DEEPSEEK_API_KEY",
        "xai" => "XAI_API_KEY",
        _ => return String::new(),
    };
    std::env::var(var).unwrap_or_default()
}

pub fn has_key(provider: &Provider) -> bool {
    if provider.kind == "cli" {
        return cli::bin(provider).is_some();
    }
    !key(provider).is_empty()
}

// ---- HTTP ------------------------------------------------------------------------

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .http_status_as_error(false)
        .build()
        .into()
}

/// The models a provider offers.
pub fn models(provider: &Provider) -> Result<Vec<String>, String> {
    if provider.kind == "cli" {
        return cli::models(provider);
    }
    let live;
    let provider = if provider.id == "hearth" {
        live = hearth_provider().ok_or_else(|| HEARTH_OFF.to_string())?;
        &live
    } else {
        provider
    };
    let base = provider.base_url.trim_end_matches('/');
    let k = key(provider);
    let a = agent(Duration::from_secs(8));
    let mut req = a.get(&format!("{base}/models"));
    if provider.kind == "anthropic" {
        req = req.header("x-api-key", &k).header("anthropic-version", "2023-06-01");
    } else if !k.is_empty() {
        req = req.header("Authorization", &format!("Bearer {k}"));
    }
    let mut resp = req.call().map_err(|e| e.to_string())?;
    let status = resp.status().as_u16();
    let body: Value = resp.body_mut().read_json().map_err(|e| e.to_string())?;
    if status >= 400 {
        return Err(error_text(&body, status));
    }
    let mut out: Vec<String> = body["data"]
        .as_array()
        .map(|a| a.iter().filter_map(|m| m["id"].as_str().map(|s| s.trim_start_matches("models/").to_string())).collect())
        .unwrap_or_default();
    out.sort();
    Ok(out)
}

fn error_text(body: &Value, status: u16) -> String {
    let msg = body["error"]["message"].as_str().or(body["error"].as_str()).or(body["message"].as_str()).unwrap_or("");
    if msg.is_empty() { format!("HTTP {status}") } else { format!("{msg} (HTTP {status})") }
}

#[derive(Clone, Debug, Default)]
pub struct Options {
    pub max_tokens: u32,
    pub temperature: f32,
    pub timeout: Duration,
    /// Where a CLI runs (the pane's folder); None: home.
    pub cwd: Option<PathBuf>,
}

/// One chat request. `messages`: [{role: system|user|assistant, content}].
/// `on_delta` gets the text as it streams; returns the whole reply.
pub fn chat(provider: &Provider, model: &str, messages: &[Value], opts: &Options, cancel: &AtomicBool, mut on_delta: impl FnMut(&str)) -> Result<String, String> {
    if provider.kind == "cli" {
        return cli::chat(provider, model, messages, opts, cancel, on_delta);
    }
    let base = provider.base_url.trim_end_matches('/');
    let k = key(provider);
    let a = agent(if opts.timeout.is_zero() { Duration::from_secs(300) } else { opts.timeout });
    let max = if opts.max_tokens == 0 { 2048 } else { opts.max_tokens };
    let mut resp = if provider.kind == "anthropic" {
        // System messages go in "system"; the rest alternate.
        let system: Vec<&str> = messages.iter().filter(|m| m["role"] == "system").filter_map(|m| m["content"].as_str()).collect();
        let rest: Vec<&Value> = messages.iter().filter(|m| m["role"] != "system").collect();
        let body = json!({"model": model, "max_tokens": max, "temperature": opts.temperature, "stream": true,
                          "system": system.join("\n\n"), "messages": rest});
        a.post(&format!("{base}/messages"))
            .header("x-api-key", &k)
            .header("anthropic-version", "2023-06-01")
            .header("content-type", "application/json")
            .send_json(&body)
            .map_err(|e| e.to_string())?
    } else {
        let mut body = json!({"model": model, "messages": messages, "stream": true, "temperature": opts.temperature, "max_tokens": max});
        if !provider.reasoning_effort.is_empty() {
            body["reasoning_effort"] = json!(provider.reasoning_effort);
        }
        let mut req = a.post(&format!("{base}/chat/completions")).header("content-type", "application/json");
        if !k.is_empty() {
            req = req.header("Authorization", &format!("Bearer {k}"));
        }
        if provider.id == "openrouter" {
            req = req.header("X-Title", "Tessera");
        }
        req.send_json(&body).map_err(|e| e.to_string())?
    };
    let status = resp.status().as_u16();
    if status >= 400 {
        let body: Value = resp.body_mut().read_json().unwrap_or(json!({}));
        return Err(error_text(&body, status));
    }
    let reader = BufReader::new(resp.body_mut().as_reader());
    let mut full = String::new();
    for line in reader.lines() {
        if cancel.load(Ordering::Relaxed) {
            return Err("cancelled".into());
        }
        let Ok(line) = line else { break };
        let Some(data) = line.strip_prefix("data:") else { continue };
        let data = data.trim();
        if data == "[DONE]" {
            break;
        }
        let Ok(v) = serde_json::from_str::<Value>(data) else { continue };
        let piece = if provider.kind == "anthropic" {
            if v["type"] == "error" {
                return Err(v["error"]["message"].as_str().unwrap_or("error").to_string());
            }
            v["delta"]["text"].as_str().unwrap_or("").to_string()
        } else {
            if let Some(e) = v.get("error") {
                return Err(e["message"].as_str().unwrap_or("error").to_string());
            }
            v["choices"][0]["delta"]["content"].as_str().unwrap_or("").to_string()
        };
        if !piece.is_empty() {
            full.push_str(&piece);
            on_delta(&piece);
        }
    }
    Ok(strip_thinking(&full))
}

/// Models that think out loud put it in <think>…</think>: not part of the answer.
pub fn strip_thinking(s: &str) -> String {
    let mut out = s.to_string();
    while let (Some(a), Some(b)) = (out.find("<think>"), out.find("</think>")) {
        if b < a {
            break;
        }
        out.replace_range(a..b + "</think>".len(), "");
    }
    out.trim().to_string()
}

// ---- configuration ------------------------------------------------------------------

/// The provider and model for a "provider/model" name.
pub fn resolve(providers: &[Provider], model_ref: &str) -> Option<(Provider, String)> {
    let (pid, model) = model_ref.split_once('/')?;
    if pid == "hearth" {
        return hearth_provider().map(|p| (p, model.to_string()));
    }
    let p = providers.iter().find(|p| p.id == pid).cloned().or_else(|| presets().into_iter().find(|p| p.id == pid))?;
    Some((p, model.to_string()))
}

// ---- Hearth's AI hub -----------------------------------------------------------------
//
// On the Hearth desktop, hearth-ai serves the desktop's models to apps as an
// OpenAI-compatible server on 127.0.0.1 (the same models, cloud rule and
// graphics-memory manager as Hearth's assistant). It says where, with a
// token, in $XDG_RUNTIME_DIR/hearth/ai-api.json while it runs. "default" and
// "fast" are the models picked in Hearth's Settings › AI › Apps.

const HEARTH_OFF: &str = "Hearth's AI hub isn't running here";

#[derive(Clone, Debug, PartialEq)]
pub struct HearthHub {
    pub url: String,
    pub token: String,
}

fn hearth_file() -> Option<PathBuf> {
    if let Some(f) = std::env::var_os("HEARTH_AI_API_FILE") {
        return Some(PathBuf::from(f));
    }
    std::env::var_os("XDG_RUNTIME_DIR").map(|d| PathBuf::from(d).join("hearth").join("ai-api.json"))
}

/// The hub, when it's running (its file is there and its process alive).
/// A small tmpfs file: cheap enough to read per request.
pub fn hearth_hub() -> Option<HearthHub> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(hearth_file()?).ok()?).ok()?;
    let url = v["url"].as_str()?.to_string();
    let token = v["token"].as_str().unwrap_or("").to_string();
    #[cfg(target_os = "linux")]
    if let Some(pid) = v["pid"].as_u64() {
        if !std::path::Path::new(&format!("/proc/{pid}")).exists() {
            return None; // left behind by a hub that died
        }
    }
    Some(HearthHub { url, token })
}

pub fn hearth_provider() -> Option<Provider> {
    let hub = hearth_hub()?;
    Some(Provider { id: "hearth".into(), name: "Hearth AI hub".into(), kind: "openai".into(), base_url: hub.url, reasoning_effort: String::new(), local: true })
}

/// Tasks answered as you type use the hub's "fast" model; the rest "default".
pub fn hearth_alias(task: &str) -> &'static str {
    if matches!(task, "inline" | "classify" | "language" | "request" | "exit" | "check") { "fast" } else { "default" }
}

// ---- coding-agent CLIs --------------------------------------------------------------
//
// Claude Code, Codex, Gemini CLI and OpenCode, signed in on their own: each
// answer is one non-interactive run, told the conversation, with no tools of
// its own (read-only where a CLI can't turn them off). Their output streams
// back as it comes.

pub mod cli {
    use super::{Options, Provider};
    use serde_json::Value;
    use std::io::{Read, Write};
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    fn home() -> PathBuf {
        std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_default()
    }

    /// Where these CLIs install themselves, beyond $PATH (a window started
    /// from the desktop may not have them on its PATH).
    fn search_path() -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
        let h = home();
        for d in [".local/bin", ".npm-global/bin", ".bun/bin", ".opencode/bin", ".claude/local", ".nix-profile/bin", ".cargo/bin", ".volta/bin"] {
            dirs.push(h.join(d));
        }
        if let Ok(u) = std::env::var("USER") {
            dirs.push(PathBuf::from(format!("/etc/profiles/per-user/{u}/bin")));
        }
        for d in ["/run/current-system/sw/bin", "/usr/local/bin", "/opt/homebrew/bin", "/usr/bin"] {
            dirs.push(PathBuf::from(d));
        }
        if let Some(a) = std::env::var_os("APPDATA") {
            dirs.push(PathBuf::from(a).join("npm"));
        }
        dirs
    }

    fn which(name: &str) -> Option<PathBuf> {
        if name.contains('/') || name.contains('\\') {
            let p = PathBuf::from(name);
            return p.is_file().then_some(p);
        }
        let exts: &[&str] = if cfg!(windows) { &[".exe", ".cmd", ""] } else { &[""] };
        search_path().into_iter().flat_map(|d| exts.iter().map(move |e| d.join(format!("{name}{e}")))).find(|f| f.is_file())
    }

    /// The CLI's program, when it's installed.
    pub fn bin(p: &Provider) -> Option<PathBuf> {
        which(if p.base_url.is_empty() { &p.id } else { &p.base_url })
    }

    fn command(p: &Provider) -> Result<Command, String> {
        let b = bin(p).ok_or_else(|| format!("{} isn't installed", p.name))?;
        let mut c = Command::new(b);
        // (Node CLIs need `node` on the PATH: the same search.)
        if let Ok(path) = std::env::join_paths(search_path()) {
            c.env("PATH", path);
        }
        c.stdin(Stdio::null()).stderr(Stdio::piped()).stdout(Stdio::piped());
        Ok(c)
    }

    fn run_quiet(p: &Provider, args: &[&str]) -> String {
        let Ok(mut c) = command(p) else { return String::new() };
        c.args(args).current_dir(home());
        let Ok(child) = c.spawn() else { return String::new() };
        // (At most 20 s: a CLI that wants to sign in waits forever.)
        let (tx, rx) = std::sync::mpsc::channel();
        let id = child.id();
        std::thread::spawn(move || {
            let _ = tx.send(child.wait_with_output());
        });
        match rx.recv_timeout(Duration::from_secs(20)) {
            Ok(Ok(o)) => String::from_utf8_lossy(&o.stdout).into_owned(),
            _ => {
                kill(id);
                String::new()
            }
        }
    }

    fn kill(pid: u32) {
        #[cfg(unix)]
        unsafe {
            libc::kill(pid as i32, libc::SIGTERM);
        }
        #[cfg(windows)]
        let _ = Command::new("taskkill").args(["/F", "/T", "/PID", &pid.to_string()]).status();
    }

    /// The models a CLI offers ("default": the one it's set to use).
    pub fn models(p: &Provider) -> Result<Vec<String>, String> {
        bin(p).ok_or_else(|| format!("{} isn't installed", p.name))?;
        let mut out = vec!["default".to_string()];
        match p.id.as_str() {
            "claude-code" => out.extend(["opus", "sonnet", "haiku"].map(String::from)),
            "codex" => {
                // (Codex keeps the list it was last given.)
                let dir = std::env::var_os("CODEX_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".codex"));
                let v: Value = std::fs::read_to_string(dir.join("models_cache.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
                for m in v["models"].as_array().into_iter().flatten() {
                    if m["visibility"] == "list" {
                        if let Some(s) = m["slug"].as_str() {
                            out.push(s.to_string());
                        }
                    }
                }
            }
            "gemini-cli" => {
                // "gemini-2.5-pro (gemini-2.5-pro)" lines, unindented.
                for l in run_quiet(p, &["models", "list"]).lines() {
                    if l.starts_with(' ') || !l.ends_with(')') {
                        continue;
                    }
                    if let Some((id, _)) = l.split_once(" (") {
                        if id != "auto" && !id.contains(' ') {
                            out.push(id.to_string());
                        }
                    }
                }
            }
            "opencode" => {
                out.extend(run_quiet(p, &["models"]).lines().map(str::trim).filter(|l| l.contains('/') && !l.contains(' ')).map(String::from));
            }
            _ => {}
        }
        Ok(out)
    }

    /// The conversation as one prompt.
    fn prompt(messages: &[Value]) -> String {
        let mut s = String::from(
            "You are the AI assistant in a terminal app's side panel. Don't use tools of your own, run anything or edit files: \
             answer in Markdown, giving commands in fenced code blocks for the user to run (their output comes back to you).\n\n",
        );
        for m in messages {
            let c = m["content"].as_str().unwrap_or("");
            match m["role"].as_str().unwrap_or("user") {
                "system" => s.push_str(&format!("{c}\n\n")),
                r => s.push_str(&format!("{}:\n{c}\n\n", r.to_uppercase())),
            }
        }
        s.push_str("ASSISTANT:\n");
        s
    }

    fn args(p: &Provider, model: &str, out_file: &Path) -> Vec<String> {
        let m = (!model.is_empty() && model != "default").then(|| model.to_string());
        let mut v: Vec<String> = Vec::new();
        let mut add = |a: &[&str]| v.extend(a.iter().map(|s| s.to_string()));
        match p.id.as_str() {
            "claude-code" => {
                add(&["-p", "--output-format", "text", "--tools", ""]);
                if let Some(m) = &m {
                    add(&["--model", m]);
                }
            }
            "codex" => {
                add(&["exec", "--skip-git-repo-check", "--sandbox", "read-only", "--color", "never", "-o"]);
                v.push(out_file.display().to_string());
                if let Some(m) = &m {
                    v.extend(["-m".into(), m.clone()]);
                }
                v.push("-".into());
            }
            "gemini-cli" => {
                add(&["--approval-mode", "plan", "-p", ""]);
                if let Some(m) = &m {
                    v.extend(["-m".into(), m.clone()]);
                }
            }
            // (Its own server, so it runs anywhere; JSON events, read until
            // its first answer is done.)
            "opencode" => {
                add(&["run", "--standalone", "--format", "json", "--agent", "plan"]);
                if let Some(m) = &m {
                    v.extend(["-m".into(), m.clone()]);
                }
            }
            _ => {}
        }
        v
    }

    pub fn chat(p: &Provider, model: &str, messages: &[Value], opts: &Options, cancel: &AtomicBool, mut on_delta: impl FnMut(&str)) -> Result<String, String> {
        let text = prompt(messages);
        let out_file = std::env::temp_dir().join(format!("tessera-codex-{}-{}.txt", std::process::id(), rand_tag()));
        let mut c = command(p)?;
        let mut a = args(p, model, &out_file);
        if p.id == "opencode" {
            a.push(text.clone()); // (opencode reads no stdin prompt)
        }
        c.args(&a).stdin(if p.id == "opencode" { Stdio::null() } else { Stdio::piped() });
        let cwd = opts.cwd.clone().filter(|d| d.is_dir()).unwrap_or_else(home);
        c.current_dir(cwd);
        let mut child = c.spawn().map_err(|e| format!("{}: {e}", p.name))?;
        if let Some(mut si) = child.stdin.take() {
            let t = text.clone();
            std::thread::spawn(move || {
                let _ = si.write_all(t.as_bytes());
            });
        }
        let mut err_pipe = child.stderr.take();
        let err_job = std::thread::spawn(move || {
            let mut e = String::new();
            if let Some(s) = err_pipe.as_mut() {
                let _ = s.read_to_string(&mut e);
            }
            e
        });
        // (Read in its own thread, so a cancel or the timeout isn't stuck
        // behind a read.)
        let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
        let mut out_pipe = child.stdout.take().unwrap();
        std::thread::spawn(move || {
            let mut buf = [0u8; 4096];
            while let Ok(n) = out_pipe.read(&mut buf) {
                if n == 0 || tx.send(buf[..n].to_vec()).is_err() {
                    break;
                }
            }
        });
        let streams = p.id == "claude-code" || p.id == "gemini-cli"; // (codex's stdout is its progress; opencode's JSON)
        let json_events = p.id == "opencode";
        let mut line_buf: Vec<u8> = Vec::new();
        let mut said = String::new();
        let mut failure = String::new();
        let limit = if opts.timeout.is_zero() { Duration::from_secs(600) } else { opts.timeout };
        let start = Instant::now();
        let mut full = Vec::new();
        let mut sent = 0;
        loop {
            if cancel.load(Ordering::Relaxed) || start.elapsed() > limit {
                let _ = child.kill();
                let _ = child.wait();
                let _ = std::fs::remove_file(&out_file);
                return Err(if cancel.load(Ordering::Relaxed) { "cancelled".into() } else { format!("{} took too long", p.name) });
            }
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(b) => {
                    full.extend_from_slice(&b);
                    if json_events {
                        line_buf.extend_from_slice(&b);
                        let mut finished = false;
                        while let Some(n) = line_buf.iter().position(|&c| c == b'\n') {
                            let line: Vec<u8> = line_buf.drain(..=n).collect();
                            let Ok(v) = serde_json::from_slice::<Value>(&line) else { continue };
                            match v["type"].as_str() {
                                Some("text") => {
                                    let t = v["part"]["text"].as_str().unwrap_or("");
                                    if !t.is_empty() {
                                        if !said.is_empty() {
                                            said.push_str("\n\n");
                                            on_delta("\n\n");
                                        }
                                        said.push_str(t);
                                        on_delta(t);
                                    }
                                }
                                Some("error") => {
                                    failure = v["error"]["data"]["message"].as_str().or(v["error"]["message"].as_str()).unwrap_or("error").to_string();
                                    finished = true;
                                }
                                Some("step_finish") if v["part"]["reason"] == "stop" => finished = true,
                                _ => {}
                            }
                        }
                        if finished {
                            let _ = child.kill();
                            break;
                        }
                    }
                    if streams {
                        // (Whole UTF-8 characters only.)
                        let upto = match std::str::from_utf8(&full[sent..]) {
                            Ok(_) => full.len(),
                            Err(e) => sent + e.valid_up_to(),
                        };
                        if upto > sent {
                            on_delta(&String::from_utf8_lossy(&full[sent..upto]));
                            sent = upto;
                        }
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(_) => break,
            }
        }
        let status = child.wait().map_err(|e| e.to_string())?;
        let err = err_job.join().unwrap_or_default();
        let mut reply = String::from_utf8_lossy(&full).into_owned();
        if json_events {
            if !failure.is_empty() {
                return Err(format!("{}: {failure}", p.name));
            }
            if !said.is_empty() {
                return Ok(super::strip_thinking(&said));
            }
            reply.clear();
        }
        if p.id == "codex" {
            reply = std::fs::read_to_string(&out_file).unwrap_or_default();
            let _ = std::fs::remove_file(&out_file);
            if !reply.is_empty() {
                on_delta(&reply);
            }
        }
        if !status.success() && reply.trim().is_empty() {
            let e = err.trim();
            let last: Vec<&str> = e.lines().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
            return Err(format!("{} failed: {}", p.name, if last.is_empty() { status.to_string() } else { last.join("\n") }));
        }
        Ok(super::strip_thinking(&strip_ansi(&reply)))
    }

    fn rand_tag() -> u64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0)
    }

    fn strip_ansi(s: &str) -> String {
        let mut out = String::with_capacity(s.len());
        let mut it = s.chars().peekable();
        while let Some(c) = it.next() {
            if c == '\u{1b}' {
                if it.peek() == Some(&'[') {
                    it.next();
                    while let Some(&n) = it.peek() {
                        it.next();
                        if ('@'..='~').contains(&n) {
                            break;
                        }
                    }
                }
                continue;
            }
            out.push(c);
        }
        out
    }
}

// ---- completion models (autocomplete) -------------------------------------------------

/// A base / fill-in-the-middle coder model (qwen2.5-coder:1.5b-base,
/// starcoder2, codestral, ...): it continues text instead of chatting, so
/// suggestions ask it with a raw prompt (`complete`), which is far quicker
/// than a chat model's answer. It can't do the other tasks.
pub fn is_completion_model(model_ref: &str) -> bool {
    let m = model_ref.to_lowercase();
    let name = m.rsplit('/').next().unwrap_or(&m);
    name.contains("base") || name.contains("starcoder") || name.contains("codestral") || name.contains("-fim") || name.contains("mellum")
}

/// The model setting a task uses, and the task to route it as. With a
/// completion model for suggestions, the other as-you-type tasks (checks,
/// # endings, guesses) go to the assistant's model instead (unless checks
/// have their own).
pub fn task_model(ai: &crate::settings::AiSettings, task: &str) -> (String, String) {
    let fast = matches!(task, "inline" | "classify" | "language" | "request" | "exit" | "check");
    if task == "check" && !ai.check_model.is_empty() {
        return (task.into(), ai.check_model.clone());
    }
    if fast && !(task != "inline" && is_completion_model(&ai.inline_model)) {
        return (task.into(), ai.inline_model.clone());
    }
    let t = if fast { "chat" } else { task };
    (t.into(), ai.chat_model.clone())
}

/// A completion model's prompt for the command being typed: the shell, the
/// folder and recent commands as a script, ending in what's typed. `asked`
/// is the inline task's message ("Recent commands:\n…\n\nComplete this
/// command line: TEXT"). Returns (prompt, typed).
pub fn completion_prompt(asked: &str, ctx: &Value) -> (String, String) {
    let (recent, typed) = asked.split_once("\n\nComplete this command line: ").unwrap_or(("", asked));
    let recent = recent.strip_prefix("Recent commands:\n").unwrap_or(recent);
    let shell = ctx["shell"].as_str().unwrap_or("bash");
    let cwd = ctx["cwd"].as_str().unwrap_or("");
    let mut p = format!("#!/usr/bin/env {shell}\n# in {cwd}\n");
    for l in recent.lines().filter(|l| !l.trim().is_empty() && !l.contains('\n')) {
        p.push_str(l);
        p.push('\n');
    }
    p.push_str(typed);
    (p, typed.to_string())
}

/// Continue `prompt` to the end of the line (OpenAI /completions).
pub fn complete(provider: &Provider, model: &str, prompt: &str, opts: &Options, cancel: &AtomicBool) -> Result<String, String> {
    let base = provider.base_url.trim_end_matches('/');
    let k = key(provider);
    let a = agent(if opts.timeout.is_zero() { Duration::from_secs(10) } else { opts.timeout });
    let body = json!({"model": model, "prompt": prompt, "max_tokens": if opts.max_tokens == 0 { 48 } else { opts.max_tokens },
                      "temperature": opts.temperature, "stop": ["\n"], "stream": false});
    let mut req = a.post(&format!("{base}/completions")).header("content-type", "application/json");
    if !k.is_empty() {
        req = req.header("Authorization", &format!("Bearer {k}"));
    }
    let mut resp = req.send_json(&body).map_err(|e| e.to_string())?;
    let status = resp.status().as_u16();
    let v: Value = resp.body_mut().read_json().unwrap_or(json!({}));
    if status >= 400 {
        return Err(error_text(&v, status));
    }
    if cancel.load(Ordering::Relaxed) {
        return Err("cancelled".into());
    }
    Ok(v["choices"][0]["text"].as_str().unwrap_or("").lines().next().unwrap_or("").trim_end().to_string())
}

/// Who answers a task. Under Hearth (ai.hearth on and its hub running), the
/// assistant, # commands and fixes use Hearth's assistant model (the hub's
/// "default"); the as-you-type tasks use Tessera's suggestions model, asked
/// through the hub so Hearth loads and unloads it with the desktop's others
/// (empty: the hub's "fast"; a cloud model with a key: directly). Anywhere
/// else, the models set in Preferences, directly.
/// The third value is where to go if the hub doesn't have the model.
pub fn route(ai: &crate::settings::AiSettings, task: &str, model_ref: &str) -> Result<(Provider, String, Option<(Provider, String)>), String> {
    let direct = resolve(&ai.providers, model_ref);
    if ai.hearth {
        if let Some(hub) = hearth_provider() {
            if model_ref.is_empty() {
                return Ok((hub, hearth_alias(task).to_string(), None));
            }
            if let Some(m) = model_ref.strip_prefix("hearth/") {
                return Ok((hub, m.to_string(), None));
            }
            if hearth_alias(task) == "default" {
                return Ok((hub, "default".to_string(), None));
            }
            return match direct {
                Some((p, m)) if !p.local => Ok((p, m, None)),
                d => Ok((hub, model_ref.to_string(), d)),
            };
        }
    }
    if model_ref.starts_with("hearth/") {
        return Err(format!("{HEARTH_OFF} (Preferences › AI)."));
    }
    direct.map(|(p, m)| (p, m, None)).ok_or_else(|| "No AI model set up (Preferences › AI).".to_string())
}

/// A model picked by name (the assistant's own pick): the hub's when it
/// says "hearth/...", else that provider's, directly.
pub fn route_explicit(ai: &crate::settings::AiSettings, model_ref: &str) -> Result<(Provider, String, Option<(Provider, String)>), String> {
    if model_ref.starts_with("hearth/") && hearth_provider().is_none() {
        return Err(format!("{HEARTH_OFF}: pick another model."));
    }
    resolve(&ai.providers, model_ref).map(|(p, m)| (p, m, None)).ok_or_else(|| format!("No provider for {model_ref} (Preferences › AI)."))
}

/// Not for chatting: embeddings, speech, images, OCR, translation, base
/// (completion) models.
fn chat_capable(name: &str) -> bool {
    let n = name.to_lowercase();
    !["embed", "ocr", "translate", "whisper", "tts", "dall-e", "moderation", "audio", "realtime", "image", "transcribe", "rerank", "search"]
        .iter()
        .any(|w| n.contains(w))
        && !is_completion_model(&n)
}

/// Every model the assistant can use here, for its picker:
/// [{group, items: [{ref, label}]}] — Hearth's hub (its default and fast,
/// then each local model), the coding-agent CLIs that are installed, then
/// each provider set up in Preferences (and Ollama if it's running).
pub fn assistant_models(ai: &crate::settings::AiSettings) -> Value {
    let hub = if ai.hearth { hearth_provider() } else { None };
    let mut provs: Vec<Provider> = ai.providers.iter().filter(|p| p.id != "hearth" && p.kind != "cli" && (p.local || has_key(p))).cloned().collect();
    for p in presets() {
        let set_up = ai.providers.iter().any(|q| q.id == p.id);
        if p.kind == "cli" && cli::bin(&p).is_some() {
            provs.insert(0, p); // (CLIs first, after the hub)
        } else if !set_up && p.id != "hearth" && p.kind != "cli" && !p.local && has_key(&p) {
            provs.push(p); // (a key in the environment)
        } else if !set_up && p.id == "ollama" {
            provs.push(p);
        }
    }
    let item = |r: String, label: String| json!({"ref": r, "label": label});
    std::thread::scope(|sc| {
        let hub_job = hub.as_ref().map(|h| sc.spawn(move || hub_models(h)));
        let jobs: Vec<_> = provs.iter().map(|p| (p, sc.spawn(move || models(p)))).collect();
        let mut groups = Vec::new();
        if let Some(Ok(items)) = hub_job.map(|j| j.join().unwrap_or_else(|_| Err(String::new()))) {
            groups.push(json!({"group": "Hearth AI hub", "items": items}));
        }
        let cli_order = |p: &Provider| presets().iter().position(|q| q.id == p.id).unwrap_or(0);
        let mut done: Vec<(&Provider, Vec<String>)> = jobs
            .into_iter()
            .filter_map(|(p, j)| j.join().ok().and_then(|r| r.ok()).map(|m| (p, m)))
            .filter(|(_, m)| !m.is_empty())
            .collect();
        done.sort_by_key(|(p, _)| (p.kind != "cli", if p.kind == "cli" { cli_order(p) } else { 0 }));
        for (p, ms) in done {
            let items: Vec<Value> = ms
                .iter()
                .filter(|m| p.kind == "cli" || chat_capable(m))
                .map(|m| item(format!("{}/{m}", p.id), m.clone()))
                .collect();
            if !items.is_empty() {
                let name = if p.name.is_empty() { p.id.clone() } else { p.name.clone() };
                groups.push(json!({"group": name, "items": items}));
            }
        }
        Value::Array(groups)
    })
}

/// The hub's models: its default and fast, then its local ones (its cloud
/// CLIs are listed as Tessera's own, which run them directly).
fn hub_models(hub: &Provider) -> Result<Vec<Value>, String> {
    let a = agent(Duration::from_secs(8));
    let mut resp = a
        .get(&format!("{}/models", hub.base_url.trim_end_matches('/')))
        .header("Authorization", &format!("Bearer {}", key(hub)))
        .call()
        .map_err(|e| e.to_string())?;
    let body: Value = resp.body_mut().read_json().map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for m in body["data"].as_array().into_iter().flatten() {
        let Some(id) = m["id"].as_str() else { continue };
        let h = &m["hearth"];
        let label = h["label"].as_str().unwrap_or(id).to_string();
        if h["available"] == json!(false) {
            continue;
        }
        let shown = match id {
            "default" => format!("Default — {label}"),
            "fast" => format!("Fast — {label}"),
            _ if h["cloud"] == json!(true) || !chat_capable(id) => continue,
            _ => label,
        };
        out.push(json!({"ref": format!("hearth/{id}"), "label": shown}));
    }
    Ok(out)
}

/// For Preferences: what "default" and "fast" stand for, from the hub's
/// model list ({running, default: {label, available}, fast: {...}}).
pub fn hearth_info() -> Value {
    let Some(p) = hearth_provider() else { return json!({"running": false}) };
    let a = agent(Duration::from_secs(8));
    let resp = a.get(&format!("{}/models", p.base_url.trim_end_matches('/'))).header("Authorization", &format!("Bearer {}", key(&p))).call();
    let mut resp = match resp {
        Ok(r) => r,
        Err(e) => return json!({"running": false, "error": e.to_string()}),
    };
    let status = resp.status().as_u16();
    let body: Value = resp.body_mut().read_json().unwrap_or(json!({}));
    if status >= 400 {
        return json!({"running": true, "error": error_text(&body, status)});
    }
    let mut out = json!({"running": true, "url": p.base_url});
    for m in body["data"].as_array().into_iter().flatten() {
        if let Some(id @ ("default" | "fast")) = m["id"].as_str() {
            out[id] = m["hearth"].clone();
        }
    }
    out
}

/// First run: Ollama on this machine, if it's there, with its smallest model
/// for suggestions and its largest for chat.
pub fn autodetect() -> Option<(Provider, String, String)> {
    let ollama = presets().into_iter().find(|p| p.id == "ollama")?;
    let a = agent(Duration::from_millis(800));
    let mut resp = a.get("http://localhost:11434/api/tags").call().ok()?;
    let v: Value = resp.body_mut().read_json().ok()?;
    let mut models: Vec<(u64, String)> = v["models"]
        .as_array()?
        .iter()
        .filter_map(|m| {
            let name = m["name"].as_str()?.to_string();
            let fam = m["details"]["family"].as_str().unwrap_or("").to_lowercase();
            // Text models only (not OCR, embeddings, translation).
            if fam.contains("ocr") || fam.contains("bert") || name.contains("embed") || name.contains("ocr") || name.contains("translate") {
                return None;
            }
            Some((m["size"].as_u64().unwrap_or(0), name))
        })
        .collect();
    if models.is_empty() {
        return None;
    }
    models.sort();
    Some((ollama, format!("ollama/{}", models[0].1), format!("ollama/{}", models.last().unwrap().1)))
}

// ---- jobs (for the UI) -------------------------------------------------------------

/// The system prompt for each use, with what Tessera knows about where the
/// user is.
pub fn system_prompt(task: &str, ctx: &Value) -> String {
    let os = std::env::consts::OS;
    let shell = ctx["shell"].as_str().unwrap_or("bash");
    let cwd = ctx["cwd"].as_str().unwrap_or("");
    let mut base = format!("You are built into Tessera, a terminal. The user's OS is {os}, shell {shell}, current folder {cwd}.");
    if let Some(a) = ctx["aliases"].as_object().filter(|a| !a.is_empty()) {
        let list: Vec<String> = a.iter().map(|(k, v)| format!("{k}='{}'", v.as_str().unwrap_or(""))).collect();
        base.push_str(&format!(" Aliases in their shell: {} (an alias runs what it stands for: judge options by that program).", list.join(", ")));
    }
    if shell == "bensh" || shell == "tessh" {
        base.push_str(BENSH_NOTES);
    }
    match task {
        "inline" => format!(
            "{base} Complete the command the user is typing. Reply with ONLY the complete command line (including what they typed), \
             no explanation, no quotes, no code fence. If you have no good completion, reply with exactly what they typed."
        ),
        "request" => format!(
            "{base} The user is writing, in plain words, what they want done in their terminal (a request the AI will turn into a command). \
             Finish their sentence with the ending they most likely mean, from their recent commands and folder: add a few words \
             (what to find, where, how). Reply with ONLY the whole request: what they typed, exactly as typed, then your ending. \
             One line, no quotes, no explanation. Only if it's plainly finished already, reply with exactly what they typed."
        ),
        "command" => format!(
            "{base} Turn the user's request into one shell command (or a short pipeline) for their shell. \
             Reply with ONLY the command, no explanation, no code fence."
        ),
        "check" => format!(
            "{base} Check the command the user is about to run. If it has a real problem (a mistake, a flag the program doesn't have, \
             something destructive or risky they may not intend), reply with one short sentence naming it. Otherwise reply with exactly OK. \
             Commands that are fine but unusual, and anything you're not sure about, are OK. You can't see their files: \
             never say a file, folder or path doesn't exist, isn't local or can't be used — any path may be real."
        ),
        "classify" => format!(
            "{base} Say what kind of text the user shows you (a command's output). Reply with exactly one word from: \
             json, csv, tsv, html, markdown, svg, yaml, xml, diff, log, code, text."
        ),
        "language" => format!(
            "{base} The user typed this into their terminal's input line. Say which language it is written in: their shell ({shell}, \
             call it bash) or a programming language. Reply with ONLY a JSON list of up to 3 guesses, most likely first, each \
             [name, probability] with lowercase names (bash, python, javascript, typescript, ruby, perl, lua, php, r, julia, go, rust, c, cpp, \
             java, kotlin, haskell, sql, ...). A command that runs a program is bash."
        ),
        "exit" => format!(
            "{base} A command the user ran exited with a status that isn't 0. Say what that exit status means for that particular \
             program (its documented meaning, e.g. from its manual), judged from the command, the status and its output: a short \
             phrase, under 15 words, about this program and this status only. Reply with ONLY that phrase. If you don't know, \
             reply with exactly unknown."
        ),
        "fix" => format!(
            "{base} The user's last command failed. From the command, its exit status and output, reply with ONLY a corrected command, \
             no explanation, no code fence."
        ),
        _ => format!(
            "{base} You are their assistant in the terminal: answer questions, explain output, and suggest commands. \
             Put each command you suggest in its own ```bash code block: the user can run it with one click (they approve each one), \
             and its output comes back to you. Keep answers short and practical."
        ),
    }
}

/// What a model needs to know of bensh (a shell language that no model has
/// seen): ordinary commands work as in any shell; the rest is Python.
const BENSH_NOTES: &str = " Their shell, bensh, runs ordinary commands, pipes and redirections as any shell does, \
    but its own lines compile to Python: words separated by spaces with no commas and no call parentheses, \
    $name is a variable, (cmd …) captures output or calls a function, `name = value` assigns, \
    and blocks (for, if, while, def) end their line with no ':' and no do/then and continue on indented lines, \
    e.g. `for p in *.py` or `if $n > 1`; a def's parameters go in brackets, `def greet [who greeting=hi]`; `print (glob *.py)`; `echo hi | str.upper | print`; `data = json.loads (cat x.json)`. \
    Never use bash's do/done, then/fi, $(...) or [[ ]].";

/// bensh for models (../../bensh/doc/ai.md, a condensed guide), sent as its own
/// first system message when the shell is bensh.
pub fn bensh_primer() -> &'static str {
    let doc = include_str!("../vendor/bensh-doc/ai.md");
    doc.split_once("-->").map(|(_, rest)| rest.trim()).unwrap_or(doc)
}

/// Whether a line being typed is bensh's own (Python-ish) rather than an
/// ordinary command, so a suggestion for it needs the primer (it makes a
/// request about twice as slow, so plain commands go without).
pub fn looks_bensh(line: &str) -> bool {
    let first = line.split_whitespace().next().unwrap_or("");
    matches!(first, "for" | "if" | "elif" | "while" | "def" | "with" | "import" | "from" | "try" | "match" | "class" | "return")
        || line.contains(['$', '(', '[', '{']) || line.contains(" = ") || line.contains(" == ")
}

/// A block being typed (the inline task's text has lines above the cursor's):
/// the message to send instead, asking for its last line only, and that
/// line. The reply goes through `block_reply`.
pub fn inline_block(asked: &str) -> Option<(String, String)> {
    let (recent, typed) = asked.rsplit_once("Complete this command line: ")?;
    let (_, last) = typed.rsplit_once('\n')?;
    Some((
        format!("{recent}The block so far (the cursor is at the end of its last line):\n{typed}\n\nComplete ONLY its last line. Reply with ONLY that line, completed: {}", last.trim()),
        typed.to_string(),
    ))
}

/// The whole text with its last line completed from a reply to
/// `inline_block` (the completed line wherever it is in the reply, at the
/// line's own indent); just `typed` when the reply has none.
pub fn block_reply(reply: &str, typed: &str, tessh: bool) -> String {
    let Some((head, last)) = typed.rsplit_once('\n') else { return typed.to_string() };
    let want = last.trim();
    let clean = strip_thinking(reply).replace('`', "");
    let line = clean.lines().map(str::trim).find(|l| l.starts_with(want)).unwrap_or(want);
    let done = if tessh { tessh_suggestion(line, want) } else { line.to_string() };
    format!("{head}\n{}{done}", &last[..last.len() - last.trim_start().len()])
}

/// tessh's block keywords: their lines end with no ':' and no do/then.
const TESSH_BLOCKS: [&str; 14] = ["for", "if", "elif", "else", "while", "def", "with", "try", "except", "finally", "class", "match", "case", "loop"];

/// A tessh suggestion without the bash or Python a model adds anyway: on a
/// block line (`if`, `for`, `def`, …) cut at a top-level ':' (Python's) or
/// do/then/done/fi/end (bash's); on any line at `do`/`done`. Never shorter
/// than what was typed. (`x = if a then b else c` is tessh: kept.)
pub fn tessh_suggestion(reply: &str, typed: &str) -> String {
    let block = TESSH_BLOCKS.contains(&reply.split_whitespace().next().unwrap_or(""));
    let start = typed.len().min(reply.len());
    let mut cut = reply.len();
    let words: &[&str] = if block { &["do", "then", "done", "fi", "end"] } else { &["do", "done"] };
    for kw in words {
        for sep in [" ", "; ", ";"] {
            let pat = format!("{sep}{kw}");
            let mut from = start;
            while let Some(i) = reply.get(from..).and_then(|r| r.find(&pat)).map(|i| i + from) {
                let end = i + pat.len();
                if reply[end..].chars().next().is_none_or(|c| !c.is_alphanumeric() && c != '_') {
                    cut = cut.min(i);
                    break;
                }
                from = end;
            }
        }
    }
    if block {
        // (Brackets and quotes as typed so far, then the first ':' outside them.)
        let (mut depth, mut quote) = (0i32, None::<char>);
        for (i, c) in reply.char_indices() {
            match (quote, c) {
                (Some(q), _) if c == q => quote = None,
                (Some(_), _) => {}
                (None, '"' | '\'') => quote = Some(c),
                (None, '(' | '[' | '{') => depth += 1,
                (None, ')' | ']' | '}') => depth -= 1,
                (None, ':') if depth <= 0 && i >= start => {
                    cut = cut.min(i);
                    break;
                }
                _ => {}
            }
        }
    }
    let out = reply[..cut].trim_end().trim_end_matches(';').trim_end();
    if out.len() < typed.len() || !out.starts_with(typed) { typed.to_string() } else { out.to_string() }
}

/// A command from a model's reply: the first code block's contents, or the
/// first non-empty line, without a "$ " prompt.
pub fn command_from(reply: &str) -> String {
    let r = strip_thinking(reply);
    let body = if let Some(start) = r.find("```") {
        let after = &r[start + 3..];
        let after = after.split_once('\n').map(|(_, b)| b).unwrap_or(after);
        after.split("```").next().unwrap_or(after)
    } else {
        &r
    };
    let line = body.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    line.trim_start_matches("$ ").trim_matches('`').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies() {
        assert_eq!(strip_thinking("<think>hmm</think> git commit"), "git commit");
        assert_eq!(command_from("```bash\n$ ls -la\n```\nThat lists."), "ls -la");
        assert_eq!(command_from("git status"), "git status");
    }

    #[test]
    fn tessh_suggestions() {
        assert_eq!(tessh_suggestion("for f in *.png do echo $f done", "for f in *."), "for f in *.png");
        assert_eq!(tessh_suggestion("for f in (glob \"*.py\"); do echo $f", "for f in (glob"), "for f in (glob \"*.py\")");
        assert_eq!(tessh_suggestion("git log --oneline | head", "git log --oneline | he"), "git log --oneline | head");
        assert_eq!(tessh_suggestion("cd ~/src/dotfiles", "cd ~/src/do"), "cd ~/src/dotfiles");
        assert_eq!(tessh_suggestion("for f in (glob \"*.txt\") do echo $f end", "for f in (glob"), "for f in (glob \"*.txt\")");
        assert_eq!(tessh_suggestion("if True:", "if True"), "if True");
        assert_eq!(tessh_suggestion("if $n > 1: print(many)", "if $n"), "if $n > 1");
        assert_eq!(tessh_suggestion("for [k v] in ({a: 1}.items):", "for [k v]"), "for [k v] in ({a: 1}.items)");
        assert_eq!(tessh_suggestion("size = if $n > 2 then big else small", "size = if"), "size = if $n > 2 then big else small");
        assert_eq!(block_reply("print \"hello\"", "if True\n  prin", true), "if True\n  print \"hello\"");
        assert_eq!(block_reply("if True\n  print hi:", "if True\n  prin", true), "if True\n  print hi");
        assert_eq!(block_reply("nothing", "if True\n  prin", true), "if True\n  prin");
        assert!(inline_block("Recent commands:\nls\n\nComplete this command line: if True\n  prin").is_some_and(|(m, _)| m.ends_with("completed: prin")));
        assert!(looks_bensh("for [k v] in ($d.it") && looks_bensh("x = [1 2") && !looks_bensh("sudo nixos-reb"));
        assert!(bensh_primer().starts_with("# bensh in brief"));
    }

    #[test]
    fn completion_models() {
        assert!(is_completion_model("ollama/qwen2.5-coder:1.5b-base"));
        assert!(!is_completion_model("ollama/qwen3.5:4b"));
        let (p, typed) = completion_prompt("Recent commands:\ngit status\nls\n\nComplete this command line: git comm", &json!({"shell": "zsh", "cwd": "/tmp"}));
        assert_eq!(typed, "git comm");
        assert_eq!(p, "#!/usr/bin/env zsh\n# in /tmp\ngit status\nls\ngit comm");
    }

    #[test]
    fn model_refs() {
        let (p, m) = resolve(&[], "ollama/qwen3.5:4b").unwrap();
        assert_eq!((p.id.as_str(), m.as_str()), ("ollama", "qwen3.5:4b"));
        let (p, m) = resolve(&[], "openrouter/anthropic/claude-sonnet").unwrap();
        assert_eq!((p.kind.as_str(), m.as_str()), ("openai", "anthropic/claude-sonnet"));
    }
}

#[cfg(test)]
mod live {
    #[test]
    #[ignore]
    fn ollama_stream() {
        let (p, m) = super::resolve(&[], "ollama/qwen3.5:4b").unwrap();
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let ctx = serde_json::json!({"cwd": "/home/ben/src/tessera", "shell": "zsh"});
        for (task, text) in [("inline", "git comm"), ("command", "find rust files changed in the last day"), ("check", "rm -rf $DIR/")] {
            let t = std::time::Instant::now();
            let msgs = vec![serde_json::json!({"role": "system", "content": super::system_prompt(task, &ctx)}), serde_json::json!({"role": "user", "content": text})];
            let mut n = 0;
            let r = super::chat(&p, &m, &msgs, &super::Options { max_tokens: 80, temperature: 0.2, ..Default::default() }, &cancel, |_| n += 1);
            println!("{task}: {r:?} ({n} pieces, {:?})", t.elapsed());
        }
        println!("models: {:?}", super::models(&p));
        println!("autodetect: {:?}", super::autodetect().map(|a| (a.1, a.2)));
    }
}

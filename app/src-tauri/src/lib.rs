use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::Manager;

fn home_dir() -> PathBuf {
    env::var("USERPROFILE")
        .or_else(|_| env::var("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
}

fn config_dir() -> PathBuf {
    home_dir().join(".gemini").join("config")
}

fn vault_path() -> PathBuf {
    config_dir().join("skills_vault.json")
}

fn hub_path() -> PathBuf {
    config_dir().join("skills")
}

fn roots_config_path() -> PathBuf {
    config_dir().join("techne_roots.json")
}

fn mcp_config_path() -> PathBuf {
    config_dir().join("mcp_config.json")
}

fn telemetry_log_path() -> PathBuf {
    config_dir().join("mcp_telemetry.jsonl")
}

fn brain_dir() -> PathBuf {
    home_dir().join(".gemini").join("antigravity").join("brain")
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RootConfig {
    pub label: String,
    pub path: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DiscoveredRoot {
    pub label: String,
    pub path: String,
    pub skill_count: usize,
    pub already_configured: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TechneSkillItem {
    pub name: String,
    pub description: String,
    pub category: String,
    pub root_group: String,
    pub source_path: String,
    pub tags: Vec<String>,
    pub directives_count: usize,
    pub templates_count: usize,
    pub file_exists: bool,
    pub frontmatter_valid: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TechneSnapshot {
    pub vault_path: String,
    pub total_indexed: usize,
    pub configured_roots: Vec<RootConfig>,
    pub root_counts: HashMap<String, usize>,
    pub broken_count: usize,
    pub skills: Vec<TechneSkillItem>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct McpUsageEvent {
    pub timestamp: String,
    pub client: String,
    pub server: String,
    pub tool: String,
    pub conversation_id: String,
    pub detected_path: String,
    pub arguments_preview: String,
    pub duration_ms: u64,
    pub status: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct McpServerStat {
    pub server: String,
    pub calls: usize,
    pub last_used: String,
    pub configured: bool,
    pub top_tools: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct McpUsageAudit {
    pub transcripts_scanned: usize,
    pub total_calls: usize,
    pub active_servers: usize,
    pub unused_configured: usize,
    pub server_stats: Vec<McpServerStat>,
    pub recent_events: Vec<McpUsageEvent>,
}

fn load_configured_roots() -> Vec<RootConfig> {
    let mut out = Vec::new();
    if let Ok(raw) = fs::read_to_string(roots_config_path()) {
        if let Ok(val) = serde_json::from_str::<Value>(&raw) {
            if let Some(arr) = val.get("roots").and_then(|r| r.as_array()) {
                for item in arr {
                    let label = item.get("label").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                    let path = item.get("path").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                    if !label.is_empty() && !path.is_empty() {
                        out.push(RootConfig {
                            label,
                            path: path.replace('/', "\\"),
                        });
                    }
                }
            }
        }
    }
    if out.is_empty() {
        out.push(RootConfig {
            label: "Hub .gemini".to_string(),
            path: hub_path().to_string_lossy().to_string(),
        });
    }
    out
}

fn classify_root(path: &str, roots: &[RootConfig]) -> String {
    let norm = path.replace('/', "\\").to_lowercase();
    for r in roots {
        let rnorm = r.path.replace('/', "\\").to_lowercase();
        if !rnorm.is_empty() && norm.starts_with(&rnorm) {
            return r.label.clone();
        }
    }
    if norm.contains(r"\.gemini\config\skills\") || norm.contains(r"\.skills-manager\skills\") {
        "Hub .gemini".to_string()
    } else {
        "Otros".to_string()
    }
}

fn check_frontmatter_quick(path: &Path) -> bool {
    if let Ok(content) = fs::read_to_string(path) {
        let trimmed = content.trim_start_matches('\u{feff}');
        if let Some(rest) = trimmed.strip_prefix("---\r\n").or_else(|| trimmed.strip_prefix("---\n")) {
            return rest.contains("\n---") || rest.contains("\r\n---");
        }
    }
    false
}

fn unquote_json_string(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Ok(s) = serde_json::from_str::<String>(trimmed) {
        return s;
    }
    trimmed.trim_matches('"').to_string()
}

fn extract_detected_path(args_text: &str) -> String {
    let cleaned = args_text.replace("\\\\", "\\");
    for drive in ["E:\\", "C:\\", "D:\\", "e:\\", "c:\\", "d:\\", "E:/", "C:/", "D:/"] {
        if let Some(idx) = cleaned.find(drive) {
            let slice = &cleaned[idx..];
            let end = slice
                .find(|c: char| c == '"' || c == '\'' || c == '\n' || c == '\r' || c == '}' || c == ',')
                .unwrap_or(slice.len());
            let cand = slice[..end].trim().trim_end_matches('\\');
            if cand.len() > 3 {
                return cand.to_string();
            }
        }
    }
    String::new()
}

#[tauri::command]
fn get_techne_snapshot() -> Result<TechneSnapshot, String> {
    let vpath = vault_path();
    let configured_roots = load_configured_roots();
    if !vpath.exists() {
        return Ok(TechneSnapshot {
            vault_path: vpath.to_string_lossy().to_string(),
            total_indexed: 0,
            configured_roots,
            root_counts: HashMap::new(),
            broken_count: 0,
            skills: Vec::new(),
        });
    }

    let raw = fs::read_to_string(&vpath).map_err(|e| format!("Error leyendo vault: {}", e))?;
    let val: Value = serde_json::from_str(&raw).map_err(|e| format!("Error parseando JSON del vault: {}", e))?;
    let arr = val.get("skills").and_then(|s| s.as_array()).cloned().unwrap_or_default();

    let mut skills = Vec::with_capacity(arr.len());
    let mut root_counts: HashMap<String, usize> = HashMap::new();
    let mut broken_count = 0usize;

    for item in arr {
        let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let description = item.get("description").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let category = item.get("category").and_then(|v| v.as_str()).unwrap_or("general").to_string();
        let source_path = item.get("source_path").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let tags: Vec<String> = item
            .get("tags")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
            .unwrap_or_default();
        let directives_count = item.get("directives").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0);
        let templates_count = item.get("templates").and_then(|v| v.as_object()).map(|o| o.len()).unwrap_or(0);

        let root_group = classify_root(&source_path, &configured_roots);
        *root_counts.entry(root_group.clone()).or_insert(0) += 1;

        let p = Path::new(&source_path);
        let file_exists = !source_path.is_empty() && p.exists();
        let frontmatter_valid = if file_exists { check_frontmatter_quick(p) } else { false };
        if file_exists && !frontmatter_valid {
            broken_count += 1;
        }

        skills.push(TechneSkillItem {
            name,
            description,
            category,
            root_group,
            source_path,
            tags,
            directives_count,
            templates_count,
            file_exists,
            frontmatter_valid,
        });
    }

    skills.sort_by(|a, b| a.root_group.cmp(&b.root_group).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));

    Ok(TechneSnapshot {
        vault_path: vpath.to_string_lossy().to_string(),
        total_indexed: skills.len(),
        configured_roots,
        root_counts,
        broken_count,
        skills,
    })
}

fn count_direct_skills(dir: &Path) -> usize {
    let mut count = 0usize;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() && p.join("SKILL.md").exists() {
                count += 1;
            }
        }
    }
    count
}

fn scan_for_skill_roots(dir: &Path, depth: usize, max_depth: usize, found: &mut Vec<(String, PathBuf, usize)>) {
    if depth > max_depth || !dir.exists() {
        return;
    }
    let skip = ["node_modules", ".git", "target", "dist", "build", ".venv", "venv", "archive", "__pycache__", "cache", "Cache"];
    let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if depth > 0 && skip.iter().any(|s| s.eq_ignore_ascii_case(name)) {
        return;
    }

    let direct = count_direct_skills(dir);
    if direct >= 2 || (direct >= 1 && name.eq_ignore_ascii_case("skills")) {
        let parent_name = dir.parent().and_then(|p| p.file_name()).and_then(|n| n.to_str()).unwrap_or("");
        let label = if name.eq_ignore_ascii_case("skills") && !parent_name.is_empty() {
            format!("{} (skills)", parent_name)
        } else if !name.is_empty() {
            name.to_string()
        } else {
            "Skills".to_string()
        };
        found.push((label, dir.to_path_buf(), direct));
        return;
    }

    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                scan_for_skill_roots(&p, depth + 1, max_depth, found);
            }
        }
    }
}

#[tauri::command]
fn discover_skill_roots() -> Result<Vec<DiscoveredRoot>, String> {
    let home = home_dir();
    let configured = load_configured_roots();
    let configured_norm: Vec<String> = configured
        .iter()
        .map(|r| r.path.replace('/', "\\").to_lowercase())
        .collect();

    let mut candidates: Vec<(String, PathBuf, usize)> = Vec::new();

    // 1. Standard AI agent hubs on any PC
    let standard_hubs = [
        ("Hub .gemini", home.join(".gemini").join("config").join("skills")),
        ("Claude Skills", home.join(".claude").join("skills")),
        ("Codex Skills", home.join(".codex").join("skills")),
        ("OpenCode Skills", home.join(".config").join("opencode").join("skills")),
        ("Cursor Skills", home.join(".cursor").join("skills")),
        ("Global Agents", home.join(".agents").join("skills")),
    ];
    for (lbl, p) in standard_hubs {
        if p.exists() {
            let cnt = count_direct_skills(&p);
            if cnt > 0 {
                candidates.push((lbl.to_string(), p, cnt));
            }
        }
    }

    // 2. Common developer workspace roots (shallow depth <= 3)
    let search_bases = [
        home.join("Projects"),
        home.join("dev"),
        home.join("workspace"),
        PathBuf::from(r"C:\dev"),
        PathBuf::from(r"D:\Projects"),
        PathBuf::from(r"E:\AI_Apps"),
        PathBuf::from(r"E:\AI-Studio"),
        PathBuf::from(r"E:\Audio-Studio"),
    ];
    for base in search_bases {
        if base.exists() {
            scan_for_skill_roots(&base, 0, 3, &mut candidates);
        }
    }

    // Deduplicate by normalized path
    let mut seen = std::collections::HashSet::new();
    let mut results = Vec::new();
    for (label, path, skill_count) in candidates {
        let p_str = path.to_string_lossy().to_string().replace('/', "\\");
        let norm = p_str.to_lowercase();
        if seen.insert(norm.clone()) {
            let already_configured = configured_norm.iter().any(|c| c == &norm);
            results.push(DiscoveredRoot {
                label,
                path: p_str,
                skill_count,
                already_configured,
            });
        }
    }

    results.sort_by(|a, b| b.skill_count.cmp(&a.skill_count).then(a.label.cmp(&b.label)));
    Ok(results)
}

#[tauri::command]
fn save_configured_roots(roots: Vec<RootConfig>) -> Result<String, String> {
    let cfg = roots_config_path();
    if let Some(parent) = cfg.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let payload = serde_json::json!({ "roots": roots });
    let text = serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?;
    fs::write(&cfg, text).map_err(|e| format!("Error guardando techne_roots.json: {}", e))?;
    Ok(format!("Raíces guardadas ({}) en {}", roots.len(), cfg.to_string_lossy()))
}

#[tauri::command]
fn get_mcp_usage_audit() -> Result<McpUsageAudit, String> {
    let mut configured_servers: Vec<String> = Vec::new();
    if let Ok(raw_cfg) = fs::read_to_string(mcp_config_path()) {
        if let Ok(val) = serde_json::from_str::<Value>(&raw_cfg) {
            if let Some(obj) = val.get("mcpServers").and_then(|s| s.as_object()) {
                for k in obj.keys() {
                    configured_servers.push(k.clone());
                }
            }
        }
    }

    let mut events: Vec<McpUsageEvent> = Vec::new();
    let mut transcripts_scanned = 0usize;

    let tel_path = telemetry_log_path();
    if tel_path.exists() {
        if let Ok(content) = fs::read_to_string(&tel_path) {
            for line in content.lines() {
                if let Ok(row) = serde_json::from_str::<Value>(line) {
                    let ts = row.get("timestamp").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let client = row.get("client").and_then(|v| v.as_str()).unwrap_or("mcp-tap").to_string();
                    let server = row.get("server").and_then(|v| v.as_str()).unwrap_or("desconocido").to_string();
                    let tool = row.get("tool").and_then(|v| v.as_str()).unwrap_or("desconocido").to_string();
                    let cwd = row.get("cwd").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let det = row.get("detected_path").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let detected_path = if !det.is_empty() { det } else { cwd };
                    let arguments_preview = row.get("arguments_preview").and_then(|v| v.as_str()).unwrap_or("{}").to_string();
                    let duration_ms = row.get("duration_ms").and_then(|v| v.as_u64()).unwrap_or(0);
                    let status = row.get("status").and_then(|v| v.as_str()).unwrap_or("ok").to_string();
                    events.push(McpUsageEvent {
                        timestamp: ts,
                        client,
                        server,
                        tool,
                        conversation_id: "telemetry-live".to_string(),
                        detected_path,
                        arguments_preview,
                        duration_ms,
                        status,
                    });
                }
            }
        }
    }

    let bdir = brain_dir();
    if bdir.exists() {
        if let Ok(conv_dirs) = fs::read_dir(&bdir) {
            for entry in conv_dirs.flatten() {
                let conv_path = entry.path();
                if !conv_path.is_dir() {
                    continue;
                }
                let conv_id = entry.file_name().to_string_lossy().to_string();
                let log_file = conv_path.join(".system_generated").join("logs").join("transcript.jsonl");
                if !log_file.exists() {
                    continue;
                }
                transcripts_scanned += 1;
                if let Ok(content) = fs::read_to_string(&log_file) {
                    for line in content.lines() {
                        if !line.contains("call_mcp_tool") {
                            continue;
                        }
                        if let Ok(row) = serde_json::from_str::<Value>(line) {
                            let ts = row.get("created_at").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            if let Some(tcalls) = row.get("tool_calls").and_then(|v| v.as_array()) {
                                for tc in tcalls {
                                    if tc.get("name").and_then(|v| v.as_str()) != Some("call_mcp_tool") {
                                        continue;
                                    }
                                    let args_obj = tc.get("args");
                                    let srv_raw = args_obj.and_then(|a| a.get("ServerName")).and_then(|v| v.as_str()).unwrap_or("desconocido");
                                    let tool_raw = args_obj.and_then(|a| a.get("ToolName")).and_then(|v| v.as_str()).unwrap_or("desconocido");
                                    let arguments_str = args_obj
                                        .and_then(|a| a.get("Arguments"))
                                        .map(|v| v.as_str().map(|s| s.to_string()).unwrap_or_else(|| v.to_string()))
                                        .unwrap_or_else(|| "{}".to_string());

                                    let server = unquote_json_string(srv_raw);
                                    let tool = unquote_json_string(tool_raw);
                                    let detected_path = extract_detected_path(&arguments_str);
                                    let preview = if arguments_str.len() > 260 {
                                        format!("{}...", &arguments_str[..260])
                                    } else {
                                        arguments_str
                                    };

                                    events.push(McpUsageEvent {
                                        timestamp: ts.clone(),
                                        client: "antigravity-log".to_string(),
                                        server,
                                        tool,
                                        conversation_id: conv_id.clone(),
                                        detected_path,
                                        arguments_preview: preview,
                                        duration_ms: 0,
                                        status: "ok".to_string(),
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    events.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));

    let mut calls_map: HashMap<String, usize> = HashMap::new();
    let mut last_map: HashMap<String, String> = HashMap::new();
    let mut tools_map: HashMap<String, HashMap<String, usize>> = HashMap::new();

    for srv in &configured_servers {
        calls_map.entry(srv.clone()).or_insert(0);
    }

    for ev in &events {
        *calls_map.entry(ev.server.clone()).or_insert(0) += 1;
        last_map.entry(ev.server.clone()).or_insert_with(|| ev.timestamp.clone());
        *tools_map.entry(ev.server.clone()).or_default().entry(ev.tool.clone()).or_insert(0) += 1;
    }

    let mut server_stats: Vec<McpServerStat> = calls_map
        .into_iter()
        .map(|(server, calls)| {
            let configured = configured_servers.contains(&server);
            let last_used = last_map.get(&server).cloned().unwrap_or_else(|| "Sin uso registrado".to_string());
            let mut tvec: Vec<(String, usize)> = tools_map.remove(&server).unwrap_or_default().into_iter().collect();
            tvec.sort_by(|a, b| b.1.cmp(&a.1));
            let top_tools: Vec<String> = tvec.into_iter().take(4).map(|(t, c)| format!("{} ({})", t, c)).collect();
            McpServerStat { server, calls, last_used, configured, top_tools }
        })
        .collect();

    server_stats.sort_by(|a, b| b.calls.cmp(&a.calls).then(a.server.cmp(&b.server)));

    let active_servers = server_stats.iter().filter(|s| s.calls > 0).count();
    let unused_configured = server_stats.iter().filter(|s| s.configured && s.calls == 0).count();
    let total_calls = events.len();
    let recent_events = events.into_iter().take(300).collect();

    Ok(McpUsageAudit {
        transcripts_scanned,
        total_calls,
        active_servers,
        unused_configured,
        server_stats,
        recent_events,
    })
}

#[tauri::command]
fn read_skill_markdown(source_path: String) -> Result<String, String> {
    let p = Path::new(&source_path);
    if !p.exists() {
        return Err(format!("Archivo no encontrado: {}", source_path));
    }
    fs::read_to_string(p).map_err(|e| format!("Error leyendo archivo: {}", e))
}

#[tauri::command]
fn save_skill_markdown(source_path: String, content: String) -> Result<String, String> {
    let p = Path::new(&source_path);
    if !p.exists() {
        return Err(format!("Archivo no encontrado: {}", source_path));
    }
    fs::write(p, content).map_err(|e| format!("Error guardando archivo: {}", e))?;
    Ok(format!("Guardado correctamente: {}", source_path))
}

#[tauri::command]
async fn sync_techne_vault() -> Result<String, String> {
    let exe_dir = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    let output = tokio::process::Command::new("python")
        .env("PYTHONPATH", &exe_dir)
        .args(["-c", "from techne.server import techne_sync_local_skills; print(techne_sync_local_skills())"])
        .output()
        .await
        .map_err(|e| format!("No se pudo ejecutar sync de Techne: {}", e))?;
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    if output.status.success() {
        Ok(stdout.trim().to_string())
    } else {
        Err(format!("{}\n{}", stdout, stderr))
    }
}

#[tauri::command]
fn open_skill_folder(source_path: String) -> Result<String, String> {
    let p = Path::new(&source_path);
    let target = if p.is_file() { p.parent().unwrap_or(p) } else { p };
    Command::new("explorer.exe")
        .arg(target)
        .spawn()
        .map_err(|e| format!("Error abriendo Explorador: {}", e))?;
    Ok(format!("Carpeta abierta: {}", target.to_string_lossy()))
}

#[tauri::command]
fn window_minimize(window: tauri::Window) {
    let _ = window.minimize();
}

#[tauri::command]
fn window_toggle_maximize(window: tauri::Window) {
    if window.is_maximized().unwrap_or(false) {
        let _ = window.unmaximize();
    } else {
        let _ = window.maximize();
    }
}

#[tauri::command]
fn window_close(window: tauri::Window) {
    let _ = window.close();
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.maximize();
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_techne_snapshot,
            discover_skill_roots,
            save_configured_roots,
            get_mcp_usage_audit,
            read_skill_markdown,
            save_skill_markdown,
            sync_techne_vault,
            open_skill_folder,
            window_minimize,
            window_toggle_maximize,
            window_close
        ])
        .run(tauri::generate_context!())
        .expect("error while running Techne Studio");
}

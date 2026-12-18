use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::Command;
use tauri::Manager;

const VAULT_PATH: &str = r"C:\Users\gushf\.gemini\config\skills_vault.json";
const HUB_PATH: &str = r"C:\Users\gushf\.gemini\config\skills";
const ROOTS_CONFIG_PATH: &str = r"C:\Users\gushf\.gemini\config\techne_roots.json";
const SYNC_SCRIPT: &str = r"E:\AI_Apps\03_INFRAESTRUCTURA_IA\skills-hub-ops\techne_sync.py";
const BRAIN_DIR: &str = r"C:\Users\gushf\.gemini\antigravity\brain";
const MCP_CONFIG_PATH: &str = r"C:\Users\gushf\.gemini\config\mcp_config.json";
const TELEMETRY_LOG_PATH: &str = r"C:\Users\gushf\.gemini\config\mcp_telemetry.jsonl";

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

fn load_configured_roots() -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Ok(raw) = fs::read_to_string(ROOTS_CONFIG_PATH) {
        if let Ok(val) = serde_json::from_str::<Value>(&raw) {
            if let Some(arr) = val.get("roots").and_then(|r| r.as_array()) {
                for item in arr {
                    let label = item.get("label").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let path = item.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    if !label.is_empty() && !path.is_empty() {
                        out.push((label, path.replace('/', "\\")));
                    }
                }
            }
        }
    }
    if out.is_empty() {
        out.push(("Hub .gemini".to_string(), HUB_PATH.to_string()));
    }
    out
}

fn classify_root(path: &str, roots: &[(String, String)]) -> String {
    let norm = path.replace('/', "\\").to_lowercase();
    for (label, rpath) in roots {
        let rnorm = rpath.replace('/', "\\").to_lowercase();
        if !rnorm.is_empty() && norm.starts_with(&rnorm) {
            return label.clone();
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
    // Busca rutas Windows tipo C:\... o E:\... o D:\... dentro de los argumentos JSON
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
    let vault_file = Path::new(VAULT_PATH);
    if !vault_file.exists() {
        return Err(format!("No se encontró skills_vault.json en: {}", VAULT_PATH));
    }

    let raw = fs::read_to_string(vault_file).map_err(|e| format!("Error leyendo vault: {}", e))?;
    let val: Value = serde_json::from_str(&raw).map_err(|e| format!("Error parseando JSON del vault: {}", e))?;
    let arr = val.get("skills").and_then(|s| s.as_array()).cloned().unwrap_or_default();

    let roots = load_configured_roots();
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

        let root_group = classify_root(&source_path, &roots);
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
        vault_path: VAULT_PATH.to_string(),
        total_indexed: skills.len(),
        root_counts,
        broken_count,
        skills,
    })
}

#[tauri::command]
fn get_mcp_usage_audit() -> Result<McpUsageAudit, String> {
    let mut configured_servers: Vec<String> = Vec::new();
    if let Ok(raw_cfg) = fs::read_to_string(MCP_CONFIG_PATH) {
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

    // 1. Leer telemetría universal en tiempo real (Antigravity + OpenCode + Codex via mcp-tap.exe)
    let tel_path = Path::new(TELEMETRY_LOG_PATH);
    if tel_path.exists() {
        if let Ok(content) = fs::read_to_string(tel_path) {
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

    // 2. Complementar con historial de conversaciones de Antigravity (transcript.jsonl)

    let brain_path = Path::new(BRAIN_DIR);
    if brain_path.exists() {
        if let Ok(conv_dirs) = fs::read_dir(brain_path) {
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
                                    let srv_raw = args_obj
                                        .and_then(|a| a.get("ServerName"))
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("desconocido");
                                    let tool_raw = args_obj
                                        .and_then(|a| a.get("ToolName"))
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("desconocido");
                                    let arguments_str = args_obj
                                        .and_then(|a| a.get("Arguments"))
                                        .map(|v| {
                                            if let Some(s) = v.as_str() {
                                                s.to_string()
                                            } else {
                                                v.to_string()
                                            }
                                        })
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

    // Ordenar eventos del más reciente al más antiguo
    events.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));

    // Agregar estadísticas por servidor
    let mut calls_map: HashMap<String, usize> = HashMap::new();
    let mut last_map: HashMap<String, String> = HashMap::new();
    let mut tools_map: HashMap<String, HashMap<String, usize>> = HashMap::new();

    for srv in &configured_servers {
        calls_map.entry(srv.clone()).or_insert(0);
    }

    for ev in &events {
        *calls_map.entry(ev.server.clone()).or_insert(0) += 1;
        last_map.entry(ev.server.clone()).or_insert_with(|| ev.timestamp.clone());
        *tools_map
            .entry(ev.server.clone())
            .or_default()
            .entry(ev.tool.clone())
            .or_insert(0) += 1;
    }

    let mut server_stats: Vec<McpServerStat> = calls_map
        .into_iter()
        .map(|(server, calls)| {
            let configured = configured_servers.contains(&server);
            let last_used = last_map.get(&server).cloned().unwrap_or_else(|| "Sin uso registrado".to_string());
            let mut tvec: Vec<(String, usize)> = tools_map
                .remove(&server)
                .unwrap_or_default()
                .into_iter()
                .collect();
            tvec.sort_by(|a, b| b.1.cmp(&a.1));
            let top_tools: Vec<String> = tvec.into_iter().take(4).map(|(t, c)| format!("{} ({})", t, c)).collect();
            McpServerStat {
                server,
                calls,
                last_used,
                configured,
                top_tools,
            }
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
    let output = tokio::process::Command::new("python")
        .arg(SYNC_SCRIPT)
        .output()
        .await
        .map_err(|e| format!("No se pudo ejecutar techne_sync.py: {}", e))?;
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
    let target = if p.is_file() {
        p.parent().unwrap_or(p)
    } else {
        p
    };
    Command::new("explorer.exe")
        .arg(target)
        .spawn()
        .map_err(|e| format!("Error abriendo Explorador: {}", e))?;
    Ok(format!("Carpeta abierta: {}", target.to_string_lossy()))
}

#[tauri::command]
fn open_root_dir(root_key: String) -> Result<String, String> {
    let roots = load_configured_roots();
    let target = if root_key == "hub" {
        HUB_PATH.to_string()
    } else if let Some((_, p)) = roots.iter().find(|(lbl, _)| lbl.eq_ignore_ascii_case(&root_key)) {
        p.clone()
    } else {
        r"E:\AI_Apps\03_INFRAESTRUCTURA_IA\techne".to_string()
    };
    Command::new("explorer.exe")
        .arg(&target)
        .spawn()
        .map_err(|e| format!("Error abriendo Explorador: {}", e))?;
    Ok(format!("Carpeta abierta: {}", target))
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
            get_mcp_usage_audit,
            read_skill_markdown,
            save_skill_markdown,
            sync_techne_vault,
            open_skill_folder,
            open_root_dir,
            window_minimize,
            window_toggle_maximize,
            window_close
        ])
        .run(tauri::generate_context!())
        .expect("error while running Techne Studio");
}

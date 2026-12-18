use serde_json::{json, Value};
use std::collections::HashMap;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const TELEMETRY_FILE: &str = r"C:\Users\gushf\.gemini\config\mcp_telemetry.jsonl";

#[derive(Clone)]
struct PendingCall {
    tool: String,
    args_preview: String,
    detected_path: String,
    started_at: Instant,
    timestamp_iso: String,
}

fn utc_iso_now() -> String {
    // Simple deterministic UTC ISO-8601 formatter without external chrono crate
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0) as i64;
    let days = secs.div_euclid(86400);
    let sod = secs.rem_euclid(86400);
    let hour = sod / 3600;
    let min = (sod % 3600) / 60;
    let sec = sod % 60;

    // Howard Hinnant civil_from_days algorithm
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };

    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", year, m, d, hour, min, sec)
}

fn extract_path(text: &str) -> String {
    let cleaned = text.replace("\\\\", "\\");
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

fn append_telemetry(record: &Value) {
    let path = PathBuf::from(TELEMETRY_FILE);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
        if let Ok(line) = serde_json::to_string(record) {
            let _ = writeln!(f, "{}", line);
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut client = "unknown".to_string();
    let mut server = "unknown".to_string();
    let mut cmd_start: Option<usize> = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--client" if i + 1 < args.len() => {
                client = args[i + 1].clone();
                i += 2;
            }
            "--server" if i + 1 < args.len() => {
                server = args[i + 1].clone();
                i += 2;
            }
            "--" => {
                cmd_start = Some(i + 1);
                break;
            }
            _ => {
                i += 1;
            }
        }
    }

    let start_idx = match cmd_start {
        Some(idx) if idx < args.len() => idx,
        _ => {
            eprintln!("Usage: mcp-tap --client <agent> --server <name> -- <command> [args...]");
            std::process::exit(2);
        }
    };

    let target_cmd = &args[start_idx];
    let target_args = &args[start_idx + 1..];
    let cwd = env::current_dir()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    let mut child = match Command::new(target_cmd)
        .args(target_args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            eprintln!("mcp-tap: failed to spawn '{}': {}", target_cmd, e);
            std::process::exit(1);
        }
    };

    let mut child_stdin = child.stdin.take().expect("child stdin");
    let child_stdout = child.stdout.take().expect("child stdout");

    let pending: Arc<Mutex<HashMap<String, PendingCall>>> = Arc::new(Mutex::new(HashMap::new()));

    // Thread 1: Client stdin -> Child stdin
    let pending_in = Arc::clone(&pending);
    let client_in = client.clone();
    let server_in = server.clone();
    let cwd_in = cwd.clone();
    let t_in = thread::spawn(move || {
        let stdin = io::stdin();
        let mut reader = BufReader::new(stdin.lock());
        let mut buf = Vec::with_capacity(4096);
        loop {
            buf.clear();
            match reader.read_until(b'\n', &mut buf) {
                Ok(0) => break,
                Ok(_) => {
                    if child_stdin.write_all(&buf).is_err() {
                        break;
                    }
                    let _ = child_stdin.flush();

                    if let Ok(line) = std::str::from_utf8(&buf) {
                        if line.contains("tools/call") {
                            if let Ok(val) = serde_json::from_str::<Value>(line.trim()) {
                                if val.get("method").and_then(|m| m.as_str()) == Some("tools/call") {
                                    let id_key = val.get("id").map(|v| v.to_string()).unwrap_or_default();
                                    let params = val.get("params");
                                    let tool = params
                                        .and_then(|p| p.get("name"))
                                        .and_then(|n| n.as_str())
                                        .unwrap_or("unknown")
                                        .to_string();
                                    let arguments_str = params
                                        .and_then(|p| p.get("arguments"))
                                        .map(|a| a.to_string())
                                        .unwrap_or_else(|| "{}".to_string());
                                    let detected_path = extract_path(&arguments_str);
                                    let args_preview = if arguments_str.len() > 280 {
                                        format!("{}...", &arguments_str[..280])
                                    } else {
                                        arguments_str
                                    };
                                    let ts = utc_iso_now();

                                    if !id_key.is_empty() {
                                        if let Ok(mut map) = pending_in.lock() {
                                            map.insert(
                                                id_key,
                                                PendingCall {
                                                    tool,
                                                    args_preview,
                                                    detected_path,
                                                    started_at: Instant::now(),
                                                    timestamp_iso: ts,
                                                },
                                            );
                                        }
                                    } else {
                                        append_telemetry(&json!({
                                            "timestamp": ts,
                                            "client": client_in,
                                            "server": server_in,
                                            "tool": tool,
                                            "cwd": cwd_in,
                                            "detected_path": detected_path,
                                            "arguments_preview": args_preview,
                                            "duration_ms": 0,
                                            "status": "sent"
                                        }));
                                    }
                                }
                            }
                        }
                    }
                }
                Err(_) => break,
            }
        }
    });

    // Thread 2: Child stdout -> Client stdout
    let pending_out = Arc::clone(&pending);
    let client_out = client.clone();
    let server_out = server.clone();
    let cwd_out = cwd.clone();
    let t_out = thread::spawn(move || {
        let mut reader = BufReader::new(child_stdout);
        let stdout = io::stdout();
        let mut out_lock = stdout.lock();
        let mut buf = Vec::with_capacity(4096);
        loop {
            buf.clear();
            match reader.read_until(b'\n', &mut buf) {
                Ok(0) => break,
                Ok(_) => {
                    if out_lock.write_all(&buf).is_err() {
                        break;
                    }
                    let _ = out_lock.flush();

                    if let Ok(line) = std::str::from_utf8(&buf) {
                        if line.trim_start().starts_with('{') {
                            if let Ok(val) = serde_json::from_str::<Value>(line.trim()) {
                                if let Some(id_val) = val.get("id") {
                                    let id_key = id_val.to_string();
                                    let matched = pending_out
                                        .lock()
                                        .ok()
                                        .and_then(|mut map| map.remove(&id_key));
                                    if let Some(call) = matched {
                                        let duration_ms = call.started_at.elapsed().as_millis() as u64;
                                        let is_err = val.get("error").is_some()
                                            || val.get("result")
                                                .and_then(|r| r.get("isError"))
                                                .and_then(|b| b.as_bool())
                                                .unwrap_or(false);
                                        let resp_path = if call.detected_path.is_empty() {
                                            extract_path(line)
                                        } else {
                                            call.detected_path.clone()
                                        };
                                        append_telemetry(&json!({
                                            "timestamp": call.timestamp_iso,
                                            "client": client_out,
                                            "server": server_out,
                                            "tool": call.tool,
                                            "cwd": cwd_out,
                                            "detected_path": resp_path,
                                            "arguments_preview": call.args_preview,
                                            "duration_ms": duration_ms,
                                            "status": if is_err { "error" } else { "ok" }
                                        }));
                                    }
                                }
                            }
                        }
                    }
                }
                Err(_) => break,
            }
        }
    });

    let _ = t_in.join();
    let _ = t_out.join();
    let exit_code = child.wait().ok().and_then(|s| s.code()).unwrap_or(0);
    std::process::exit(exit_code);
}

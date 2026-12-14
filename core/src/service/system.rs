//! Layanan sistem shell: terminal terintegrasi sederhana,
//! monitor proses aplikasi (CPU/RAM), dan cek pembaruan
//! GitHub Releases (hanya memberi tahu, tidak memasang).

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Hasil satu perintah terminal terintegrasi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalResult {
    pub command: String,
    pub output: String,
    pub exit_code: Option<i32>,
}

/// Jalankan perintah shell pengguna sendiri (`sh -c` di Unix,
/// `cmd /C` di Windows) dengan batas waktu kasar lewat
/// polling; output stdout+stderr digabung.
pub fn run_shell_command(command: &str) -> TerminalResult {
    let command = command.trim().to_string();
    if command.is_empty() {
        return TerminalResult {
            command,
            output: String::new(),
            exit_code: None,
        };
    }
    #[cfg(windows)]
    let mut process = Command::new("cmd");
    #[cfg(windows)]
    process.args(["/C", &command]);
    #[cfg(not(windows))]
    let mut process = Command::new("sh");
    #[cfg(not(windows))]
    process.args(["-c", &command]);
    let child = process
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(error) => {
            return TerminalResult {
                command,
                output: format!("gagal menjalankan shell: {error}"),
                exit_code: None,
            }
        }
    };
    let started = Instant::now();
    while let Ok(None) = child.try_wait() {
        if started.elapsed() > Duration::from_secs(30) {
            let _ = child.kill();
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    match child.wait_with_output() {
        Ok(output) => {
            let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
            let stderr = String::from_utf8_lossy(&output.stderr);
            if !stderr.trim().is_empty() {
                if !text.is_empty() && !text.ends_with('\n') {
                    text.push('\n');
                }
                text.push_str(&stderr);
            }
            if text.len() > 64 * 1024 {
                text.truncate(64 * 1024);
                text.push_str("\n…(output dipotong)");
            }
            TerminalResult {
                command,
                output: text,
                exit_code: output.status.code(),
            }
        }
        Err(error) => TerminalResult {
            command,
            output: format!("gagal membaca output: {error}"),
            exit_code: None,
        },
    }
}

/// Statistik proses aplikasi saat ini.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProcessStats {
    pub pid: u32,
    /// RSS dalam MiB (0 bila tidak terbaca di platform ini).
    pub memory_mib: f64,
    /// Waktu CPU kumulatif detik (user+system).
    pub cpu_seconds: f64,
    pub threads: u32,
}

/// Baca statistik proses sendiri. Linux/FreeBSD lewat /proc;
/// platform lain mengembalikan pid saja (jujur, bukan tebakan).
pub fn process_stats() -> ProcessStats {
    let pid = std::process::id();
    let mut stats = ProcessStats {
        pid,
        memory_mib: 0.0,
        cpu_seconds: 0.0,
        threads: 0,
    };
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("VmRSS:") {
                let kib: f64 = rest
                    .trim()
                    .trim_end_matches("kB")
                    .trim()
                    .parse()
                    .unwrap_or(0.0);
                stats.memory_mib = kib / 1024.0;
            }
            if let Some(rest) = line.strip_prefix("Threads:") {
                stats.threads = rest.trim().parse().unwrap_or(0);
            }
        }
    }
    if let Ok(stat) = std::fs::read_to_string("/proc/self/stat") {
        // Field sesudah comm "(...)": utime=14, stime=15 (1-based),
        // satuan clock tick (umumnya 100/detik).
        if let Some(close) = stat.rfind(')') {
            let fields: Vec<&str> = stat[close + 2..].split_whitespace().collect();
            // fields[0] = state (field 3), utime field 14 -> indeks 11.
            let utime: f64 = fields.get(11).and_then(|v| v.parse().ok()).unwrap_or(0.0);
            let stime: f64 = fields.get(12).and_then(|v| v.parse().ok()).unwrap_or(0.0);
            stats.cpu_seconds = (utime + stime) / 100.0;
        }
    }
    stats
}

/// Info rilis terbaru GitHub.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    pub tag: String,
    pub name: String,
    pub url: String,
    pub newer: bool,
}

/// Cek rilis terbaru repo (GitHub API publik). Hanya membaca;
/// pemasangan tetap manual oleh pengguna.
pub async fn check_latest_release(repo: &str, current_version: &str) -> Result<UpdateInfo, String> {
    let client = reqwest::Client::builder()
        .user_agent("nyawit-api")
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let response = client
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("cek pembaruan gagal: {e}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "cek pembaruan gagal: GitHub menjawab {}",
            response.status()
        ));
    }
    let value: serde_json::Value = response
        .json()
        .await
        .map_err(|e| format!("respons GitHub tidak valid: {e}"))?;
    let tag = value
        .get("tag_name")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_string();
    Ok(UpdateInfo {
        newer: domain::version_is_newer(&tag, current_version),
        name: value
            .get("name")
            .and_then(serde_json::Value::as_str)
            .unwrap_or(&tag)
            .to_string(),
        url: value
            .get("html_url")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string(),
        tag,
    })
}

/// Buka URL/file di browser sistem (Collection Apps +
/// `bru.visualize` lanjutan; GPUI tidak punya webview).
pub fn open_in_browser(target: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let mut command = Command::new("open");
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut command = Command::new("cmd");
        command.args(["/C", "start", ""]);
        command
    };
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let mut command = Command::new("xdg-open");
    command
        .arg(target)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("gagal membuka browser sistem: {error}"))
}

/// Buka folder di file explorer sistem (Explorer/Finder/xdg-open).
pub fn open_folder_in_explorer(path: &std::path::Path) -> Result<(), String> {
    if !path.exists() {
        std::fs::create_dir_all(path)
            .map_err(|error| format!("gagal membuat folder {}: {error}", path.display()))?;
    }
    #[cfg(target_os = "macos")]
    let mut command = Command::new("open");
    #[cfg(target_os = "windows")]
    let mut command = Command::new("explorer");
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let mut command = Command::new("xdg-open");
    command
        .arg(path)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("gagal membuka folder: {error}"))
}

/// Tulis HTML ke file sementara lalu buka di browser sistem;
/// mengembalikan path file sementara itu.
pub fn open_html_in_browser(html: &str, title: &str) -> Result<String, String> {
    let slug: String = title
        .chars()
        .map(|ch| {
            if ch.is_alphanumeric() {
                ch.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let path = std::env::temp_dir().join(format!(
        "nyawit-app-{}-{}.html",
        if slug.is_empty() { "collection" } else { &slug },
        std::process::id()
    ));
    std::fs::write(&path, html).map_err(|error| error.to_string())?;
    open_in_browser(&path.display().to_string())?;
    Ok(path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_menjalankan_perintah() {
        let result = run_shell_command("echo halo-nyawit");
        assert!(result.output.contains("halo-nyawit"), "{result:?}");
        assert_eq!(result.exit_code, Some(0));
    }

    #[test]
    fn statistik_proses_terbaca() {
        let stats = process_stats();
        assert_eq!(stats.pid, std::process::id());
    }
}

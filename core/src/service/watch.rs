//! File watching folder data (crate `notify`): perubahan file
//! collection `collections/*.nyawit.yaml` dan `.env` di folder
//! data memicu auto-refresh GUI. Polling non-blocking dari shell
//! GPUI (tanpa thread tambahan di sisi UI).

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

use notify::{RecursiveMode, Watcher};

/// Perubahan yang terdeteksi sejak poll terakhir.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct WatchEvent {
    pub collections_changed: bool,
    pub dotenv_changed: bool,
}

impl WatchEvent {
    pub fn any(self) -> bool {
        self.collections_changed || self.dotenv_changed
    }
}

pub struct DataWatcher {
    _watcher: notify::RecommendedWatcher,
    receiver: Receiver<Vec<PathBuf>>,
    collections_dir: PathBuf,
    dotenv_path: PathBuf,
}

impl DataWatcher {
    /// Awasi `collections_dir` (rekursif) + folder induk `.env`.
    pub fn new(collections_dir: &Path, dotenv_path: &Path) -> Result<Self, String> {
        let (sender, receiver) = channel::<Vec<PathBuf>>();
        let mut watcher =
            notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
                if let Ok(event) = result {
                    let _ = sender.send(event.paths);
                }
            })
            .map_err(|error| error.to_string())?;
        watcher
            .watch(collections_dir, RecursiveMode::Recursive)
            .map_err(|error| error.to_string())?;
        if let Some(parent) = dotenv_path.parent() {
            // Non-rekursif: hanya .env di folder data; file sesi/
            // history yang ditulis aplikasi sendiri disaring di poll.
            let _ = watcher.watch(parent, RecursiveMode::NonRecursive);
        }
        Ok(Self {
            _watcher: watcher,
            receiver,
            collections_dir: collections_dir.to_path_buf(),
            dotenv_path: dotenv_path.to_path_buf(),
        })
    }

    /// Ambil semua event tertunda tanpa menunggu.
    pub fn poll(&self) -> WatchEvent {
        let mut event = WatchEvent::default();
        while let Ok(paths) = self.receiver.try_recv() {
            for path in paths {
                if path == self.dotenv_path {
                    event.dotenv_changed = true;
                } else if path.starts_with(&self.collections_dir)
                    && path.extension().is_some_and(|ext| {
                        ext.eq_ignore_ascii_case("yaml") || ext.eq_ignore_ascii_case("json")
                    })
                {
                    event.collections_changed = true;
                }
            }
        }
        event
    }
}

/// Parse isi `.env`: `KUNCI=nilai`, `export KUNCI=nilai`, quote
/// tunggal/ganda, komentar `#`. Nilai tanpa quote: komentar
/// ` #...` di akhir dibuang.
pub fn parse_dotenv(text: &str) -> Vec<(String, String)> {
    let mut vars = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line).trim();
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if key.is_empty()
            || !key
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            continue;
        }
        let value = value.trim();
        // Nilai ter-quote boleh diikuti komentar: 'x' # catatan.
        let value = if value.starts_with(['"', '\'']) {
            let quote = value.chars().next().unwrap_or('"');
            match value[1..].find(quote) {
                Some(end) => &value[..end + 2],
                None => value,
            }
        } else {
            value
        };
        let value = if value.len() >= 2
            && ((value.starts_with('"') && value.ends_with('"'))
                || (value.starts_with('\'') && value.ends_with('\'')))
        {
            value[1..value.len() - 1].to_string()
        } else {
            value.split(" #").next().unwrap_or(value).trim().to_string()
        };
        vars.push((key.to_string(), value));
    }
    vars
}

/// Baca `.env` bila ada (kosong bila tidak ada/gagal).
pub fn load_dotenv(path: &Path) -> Vec<(String, String)> {
    std::fs::read_to_string(path).map_or_default(|text| parse_dotenv(&text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_dotenv_benar() {
        let vars = parse_dotenv(
            "# komentar\nHOST=https://a.b\nexport TOKEN=\"rahasia x\"\nKOSONG=\n\
             NAMA='sawit' # komentar\nBUKAN BARIS\n",
        );
        assert_eq!(
            vars,
            vec![
                ("HOST".to_string(), "https://a.b".to_string()),
                ("TOKEN".to_string(), "rahasia x".to_string()),
                ("KOSONG".to_string(), String::new()),
                ("NAMA".to_string(), "sawit".to_string()),
            ]
        );
    }

    #[test]
    fn watcher_mendeteksi_perubahan_collection_dan_dotenv() {
        let root = std::env::temp_dir().join(format!("nyawit-watch-test-{}", std::process::id()));
        let collections = root.join("collections");
        std::fs::create_dir_all(&collections).expect("mkdir");
        let dotenv = root.join(".env");
        std::fs::write(&dotenv, "A=1\n").expect("env");
        let watcher = DataWatcher::new(&collections, &dotenv).expect("watcher");
        std::fs::write(collections.join("toko.nyawit.yaml"), "name: Toko\n").expect("tulis");
        std::fs::write(&dotenv, "A=2\n").expect("tulis env");
        let mut event = WatchEvent::default();
        for _ in 0..50 {
            let polled = watcher.poll();
            event.collections_changed |= polled.collections_changed;
            event.dotenv_changed |= polled.dotenv_changed;
            if event.collections_changed && event.dotenv_changed {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert!(event.collections_changed, "collection tidak terdeteksi");
        assert!(event.dotenv_changed, ".env tidak terdeteksi");
        let _ = std::fs::remove_dir_all(&root);
    }
}

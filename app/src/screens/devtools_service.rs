//! Layanan shell yang tersisa dari halaman Devtools lama:
//! cek pembaruan + monitor proses (dipakai Settings/Tentang).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl Shell {
    /// Cek rilis GitHub di thread latar (notifikasi saja,
    /// tidak pernah memasang diam-diam).
    pub(crate) fn check_updates(&mut self, _cx: &mut Context<Self>) {
        if self.devtools.update_rx.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel::<Result<nyawit_core::UpdateInfo, String>>();
        self.devtools.update_rx = Some(rx);
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            let result = match runtime {
                Ok(runtime) => runtime.block_on(nyawit_core::check_latest_release(
                    "nyawit-dev/nyawit-api-rust",
                    env!("CARGO_PKG_VERSION"),
                )),
                Err(error) => Err(error.to_string()),
            };
            let _ = tx.send(result);
        });
        self.status_left = "Mengecek pembaruan…".into();
    }
    pub(crate) fn refresh_monitor(&mut self) {
        let stats = nyawit_core::process_stats();
        let (last_cpu, last_at) = self.devtools.last_cpu;
        let elapsed = last_at.elapsed().as_secs_f64();
        let cpu_percent = if elapsed > 0.1 && stats.cpu_seconds >= last_cpu {
            ((stats.cpu_seconds - last_cpu) / elapsed * 100.0).min(999.0)
        } else {
            0.0
        };
        self.devtools.last_cpu = (stats.cpu_seconds, std::time::Instant::now());
        self.devtools.monitor_text = format!(
            "pid {} · CPU {:.1}% · RAM {:.1} MiB · {} thread",
            stats.pid, cpu_percent, stats.memory_mib, stats.threads
        );
        self.status_right = format!("CPU {:.0}% · {:.0} MiB", cpu_percent, stats.memory_mib).into();
    }
}

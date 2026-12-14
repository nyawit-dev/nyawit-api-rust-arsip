//! Modul: `devtools_svc` (pecahan main.rs tahap 2, mekanis).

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
        self.status_left = "mengecek pembaruan…".into();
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
    pub(crate) fn run_terminal(&mut self, cx: &mut Context<Self>) {
        let command = self.overlays.terminal_input.trim().to_string();
        if command.is_empty() || self.overlays.terminal_rx.is_some() {
            return;
        }
        self.overlays.terminal_input.clear();
        let (tx, rx) = std::sync::mpsc::channel();
        self.overlays.terminal_rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(nyawit_core::run_shell_command(&command));
        });
        cx.notify();
    }

    // ---------------------------------------------------------
    // Mock server (shell menjalankan server core)
    // ---------------------------------------------------------
    pub(crate) fn sync_mock_running(&self, cx: &mut Context<Self>) {
        let running: BTreeMap<String, u16> = self
            .services
            .mock_servers
            .iter()
            .map(|(name, server)| (name.clone(), server.port))
            .collect();
        let view = self.panels.mock.clone();
        view.update(cx, |view, cx| view.set_running(running, cx));
    }
    pub(crate) fn start_mock(&mut self, config: &MockServerConfig, cx: &mut Context<Self>) {
        if let Some(old) = self.services.mock_servers.remove(&config.name) {
            old.stop();
        }
        match nyawit_core::start_mock_server(config.clone(), "127.0.0.1") {
            Ok(server) => {
                let url = server.url();
                self.services
                    .mock_servers
                    .insert(config.name.clone(), server);
                self.status_left = format!("mock {} jalan di {url}", config.name).into();
                self.notify_user(&format!("Mock {} jalan di {url}", config.name));
            }
            Err(error) => {
                self.status_left = error.clone().into();
                let view = self.panels.mock.clone();
                view.update(cx, |view, cx| view.set_status(error, cx));
            }
        }
        self.sync_mock_running(cx);
        cx.notify();
    }
    pub(crate) fn stop_mock(&mut self, name: &str, cx: &mut Context<Self>) {
        if let Some(server) = self.services.mock_servers.remove(name) {
            server.stop();
            self.status_left = format!("mock {name} berhenti").into();
        }
        self.sync_mock_running(cx);
        cx.notify();
    }
    pub(crate) fn push_mock(&mut self, mock: MockServerConfig, cx: &mut Context<Self>) {
        let Some(storage) = &self.container.storage else {
            self.status_left = "storage tidak tersedia".into();
            cx.notify();
            return;
        };
        let mut mocks = storage.load_mocks().unwrap_or_default();
        mocks.retain(|existing| existing.name != mock.name);
        let name = mock.name.clone();
        let routes = mock.routes.len();
        mocks.push(mock);
        Shell::report_save(&mut self.status_left, storage.save_mocks(&mocks), "simpan");
        let view = self.panels.mock.clone();
        view.update(cx, |view, cx| view.set_mocks(mocks, cx));
        self.nav.go(SidebarSection::Mock);
        self.status_left = format!("mock {name} dibuat ({routes} route)").into();
        cx.notify();
    }
    pub(crate) fn create_mock_from_collection(&mut self, name: &str, cx: &mut Context<Self>) {
        let collections = self
            .container
            .manage_collections
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        if let Some(collection) = collections.iter().find(|c| c.name == name) {
            let mock = domain::mock_from_collection(collection, 4010);
            self.push_mock(mock, cx);
        } else {
            self.status_left = format!("collection {name} tidak ditemukan").into();
            cx.notify();
        }
    }
    pub(crate) fn create_mock_from_openapi(&mut self, path: &str, cx: &mut Context<Self>) {
        let result = std::fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|text| migration::mock_from_openapi(&text, 4010));
        match result {
            Ok(mock) => self.push_mock(mock, cx),
            Err(error) => {
                self.status_left = format!("mock dari OpenAPI gagal: {error}").into();
                cx.notify();
            }
        }
    }

    // ---------------------------------------------------------
    // Command palette + shortcut global
    // ---------------------------------------------------------
}

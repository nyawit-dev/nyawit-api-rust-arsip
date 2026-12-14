//! Modul: `runner_svc` (pecahan main.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl Shell {
    /// Jalankan runner GUI di thread latar: hasil live + timeline
    /// dijembatani per request, stop lewat `AtomicBool`.
    #[allow(clippy::too_many_lines)]
    pub(crate) fn start_runner(&mut self, config: &domain::RunnerConfig, cx: &mut Context<Self>) {
        self.services.runner_running = true;
        let collections = self
            .container
            .manage_collections
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        let Some(collection) = collections
            .into_iter()
            .find(|collection| collection.name == config.collection_name)
        else {
            self.status_left = "collection runner tidak ditemukan".into();
            cx.notify();
            return;
        };
        let data_rows = if config.data_file.trim().is_empty() {
            Vec::new()
        } else {
            match std::fs::read_to_string(config.data_file.trim())
                .map_err(|e| e.to_string())
                .and_then(|text| {
                    domain::parse_data_file(
                        &text,
                        config.data_file.to_ascii_lowercase().ends_with(".json"),
                    )
                }) {
                Ok(rows) => rows,
                Err(error) => {
                    self.status_left = format!("data file gagal: {error}").into();
                    cx.notify();
                    return;
                }
            }
        };
        let plan = domain::plan_runs(&collection, config, &data_rows);
        if plan.is_empty() {
            self.status_left = "runner: tidak ada request terpilih".into();
            cx.notify();
            return;
        }
        self.services.runner_stop.store(false, Ordering::Relaxed);
        let stop = self.services.runner_stop.clone();
        let runner = self.container.scripted_runner.clone();
        let settings = collection.effective_settings(&self.settings);
        let workspace_vars = self.workspace_variables();
        let env = self.active_environment();
        let config = config.clone();
        let prompt_values: BTreeMap<String, String> = settings
            .prompt_variables
            .iter()
            .map(|var| (var.name.clone(), var.value.clone()))
            .collect();
        let view = self.panels.runner.clone();
        view.update(cx, |view, cx| {
            view.clear_results(cx);
            view.set_running(true, cx);
        });
        self.session.push_recent(&collection.name);
        self.status_left = format!("runner {}: {} langkah", collection.name, plan.len()).into();
        cx.notify();

        let (sender, receiver) = std::sync::mpsc::channel::<RunnerBridge>();
        let started = std::time::Instant::now();
        std::thread::spawn(move || {
            let mut state = runner.initial_state_with_workspace(
                &settings,
                &env,
                Some(&collection),
                "",
                &workspace_vars,
            );
            let prompt: PromptFn = Rc::new(move |name| prompt_values.get(name).cloned());
            let report = runner.run_plan(
                &collection,
                &config,
                &plan,
                &settings,
                &mut state,
                &prompt,
                &stop,
                |result, planned| {
                    let status = result
                        .response
                        .as_ref()
                        .map_or_else(|| "-".to_string(), |r| r.status.to_string());
                    let verdict = if result.skipped {
                        "DILEWATI"
                    } else if result.all_passed() {
                        "LULUS"
                    } else {
                        "GAGAL"
                    };
                    let _ = sender.send(RunnerBridge::Line(
                        format!(
                            "[{}] iterasi {} {} {} -> {} (test {}/{})",
                            verdict,
                            planned.iteration + 1,
                            result.request.method,
                            result.request.name,
                            status,
                            result.tests.iter().filter(|t| t.passed).count(),
                            result.tests.len()
                        ),
                        TimelineEntry {
                            label: result.request.name.clone(),
                            detail: format!("{verdict} status {status}"),
                            at_ms: started.elapsed().as_millis(),
                        },
                    ));
                },
            );
            let _ = sender.send(RunnerBridge::Done(report.summary_line()));
        });
        let entity = cx.entity().clone();
        cx.spawn(async move |_, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(200))
                .await;
            let mut done = false;
            let mut lines = Vec::new();
            loop {
                match receiver.try_recv() {
                    Ok(RunnerBridge::Line(line, entry)) => lines.push((line, entry)),
                    Ok(RunnerBridge::Done(summary)) => {
                        lines.push((
                            summary,
                            TimelineEntry {
                                label: "runner selesai".to_string(),
                                detail: String::new(),
                                at_ms: started.elapsed().as_millis(),
                            },
                        ));
                        done = true;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        done = true;
                        break;
                    }
                }
            }
            entity.update(cx, |this, cx| {
                let view = this.panels.runner.clone();
                for (line, entry) in lines {
                    let line_clone = line.clone();
                    view.update(cx, |view, cx| {
                        view.append_result(line_clone, cx);
                        view.append_timeline(entry, cx);
                    });
                    this.status_left = line.into();
                }
                if done {
                    this.services.runner_running = false;
                    view.update(cx, |view, cx| view.set_running(false, cx));
                    this.refresh_history(cx);
                }
                cx.notify();
            });
            if done {
                break;
            }
        })
        .detach();
    }
    pub(crate) fn refresh_collections(&mut self, cx: &mut Context<Self>) {
        let collections = self
            .container
            .manage_collections
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        let view = self.panels.collections.clone();
        let runner_view = self.panels.runner.clone();
        view.update(cx, |view, cx| view.set_collections(collections.clone(), cx));
        runner_view.update(cx, |view, cx| view.set_collections(collections.clone(), cx));
        let mock_view = self.panels.mock.clone();
        mock_view.update(cx, |view, cx| view.set_collections(collections, cx));
        self.sync_editor_variables(cx);
    }
    pub(crate) fn refresh_environments(&mut self, cx: &mut Context<Self>) {
        let envs = self
            .container
            .manage_environments
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        let active = self.settings.active_environment.clone();
        let view = self.panels.environments.clone();
        view.update(cx, |view, cx| view.set_environments(envs, active, cx));
        self.sync_editor_variables(cx);
    }
    pub(crate) fn refresh_history(&mut self, cx: &mut Context<Self>) {
        let entries = self
            .container
            .manage_history
            .as_ref()
            .and_then(|uc| uc.execute_list().ok())
            .unwrap_or_default();
        let view = self.panels.history.clone();
        view.update(cx, |view, cx| view.set_entries(entries, cx));
    }
    pub(crate) fn refresh_cookies(&mut self, cx: &mut Context<Self>) {
        let jar = self
            .container
            .manage_cookies
            .as_ref()
            .and_then(|uc| uc.load().ok())
            .unwrap_or_default();
        let view = self.panels.cookies.clone();
        view.update(cx, |view, cx| view.set_jar(jar, cx));
    }
}

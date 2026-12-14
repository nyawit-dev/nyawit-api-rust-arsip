//! Modul: `settings_svc` (pecahan lib.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl CollectionsView {
    pub(crate) fn open_settings(
        &mut self,
        index: usize,
        folder: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        let Some(collection) = self.collections.get(index) else {
            return;
        };
        let state = match folder {
            None => SettingsState {
                collection: index,
                folder: None,
                tab: SettingsTab::Auth,
                auth_text: format!(
                    "type={}\n{}",
                    collection.auth.kind_name(),
                    auth_to_lines(&collection.auth)
                ),
                headers_text: headers_to_bulk(&collection.headers),
                vars_text: vars_to_text(&collection.variables),
                pre_text: collection.pre_request_script.clone(),
                post_text: collection.post_response_script.clone(),
                tests_text: collection.tests_script.clone(),
                assertions_text: domain::assertions_to_lines(&collection.assertions),
                docs_text: collection.docs.clone(),
                presets_text: presets_to_text(&collection.presets),
                advanced_text: advanced_to_text(collection),
                app_text: collection.app_html.clone(),
            },
            Some(path) => {
                let Some(folder) = collection.folders.iter().find(|f| f.name == path) else {
                    return;
                };
                SettingsState {
                    collection: index,
                    folder: Some(path.to_string()),
                    tab: SettingsTab::Auth,
                    auth_text: format!(
                        "type={}\n{}",
                        folder.auth.kind_name(),
                        auth_to_lines(&folder.auth)
                    ),
                    headers_text: headers_to_bulk(&folder.headers),
                    vars_text: vars_to_text(&folder.variables),
                    pre_text: folder.pre_request_script.clone(),
                    post_text: folder.post_response_script.clone(),
                    tests_text: folder.tests_script.clone(),
                    assertions_text: domain::assertions_to_lines(&folder.assertions),
                    docs_text: folder.docs.clone(),
                    presets_text: String::new(),
                    advanced_text: String::new(),
                    app_text: String::new(),
                }
            }
        };
        self.settings = Some(state);
        self.active = ActiveField::SettingsAuth;
        cx.notify();
    }
    pub(crate) fn save_settings(&mut self, cx: &mut Context<Self>) {
        let Some(state) = &self.settings else {
            return;
        };
        let index = state.collection;
        let folder_path = state.folder.clone();
        let mut lines = state.auth_text.lines();
        let kind = lines
            .next()
            .and_then(|line| line.split_once('='))
            .map_or("inherit", |(_, kind)| kind.trim())
            .to_string();
        let rest = lines.collect::<Vec<_>>().join("\n");
        let auth = auth_from_lines(&kind, &rest);
        let headers = headers_from_bulk(&state.headers_text);
        let variables = vars_from_text(&state.vars_text);
        let pre = state.pre_text.clone();
        let post = state.post_text.clone();
        let tests = state.tests_text.clone();
        let assertions = domain::assertions_from_lines(&state.assertions_text);
        let docs = state.docs_text.clone();
        let presets = presets_from_text(&state.presets_text);
        let advanced = state.advanced_text.clone();
        let app_html = state.app_text.clone();
        if let Some(collection) = self.collections.get_mut(index) {
            match &folder_path {
                None => {
                    collection.auth = auth;
                    collection.headers = headers;
                    collection.variables = variables;
                    collection.pre_request_script = pre;
                    collection.post_response_script = post;
                    collection.tests_script = tests;
                    collection.assertions = assertions;
                    collection.docs = docs;
                    collection.presets = presets;
                    apply_advanced_text(collection, &advanced);
                    collection.app_html = app_html;
                }
                Some(path) => {
                    if let Some(folder) = collection.folders.iter_mut().find(|f| &f.name == path) {
                        folder.auth = auth;
                        folder.headers = headers;
                        folder.variables = variables;
                        folder.pre_request_script = pre;
                        folder.post_response_script = post;
                        folder.tests_script = tests;
                        folder.assertions = assertions;
                        folder.docs = docs;
                    }
                }
            }
            self.status = "settings tersimpan".to_string();
            self.emit_changed(index, None, cx);
        }
        cx.notify();
    }
    pub(crate) fn use_first_preset(&mut self, cx: &mut Context<Self>) {
        // Preset dari teks yang sedang diedit (belum tentu tersimpan).
        let Some(state) = &self.settings else {
            return;
        };
        let presets = presets_from_text(&state.presets_text);
        let Some(preset) = presets.first() else {
            self.status = "belum ada preset; tulis satu baris preset dulu".to_string();
            cx.notify();
            return;
        };
        let request = preset.to_request();
        if let Some(collection) = self.collections.get(state.collection).cloned() {
            cx.emit(CollectionsEvent::Selected(
                Box::new(request),
                Box::new(collection),
            ));
        }
        cx.notify();
    }
    pub(crate) fn filtering(&self) -> bool {
        !self.search.trim().is_empty() || self.tag_filter.is_some()
    }
}

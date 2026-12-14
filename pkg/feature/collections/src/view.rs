//! Modul: `view` (pecahan lib.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl CollectionsView {
    pub fn new(theme: Theme, collections: Vec<Collection>, cx: &mut Context<Self>) -> Self {
        let expanded = (0..collections.len())
            .map(|index| format!("{index}:"))
            .collect();
        Self {
            theme,
            collections,
            expanded,
            selected: None,
            search: String::new(),
            tag_filter: None,
            clipboard: None,
            import_path: String::new(),
            import_open: false,
            rename_text: String::new(),
            renaming: false,
            menu_for: None,
            tags_expanded: false,
            settings: None,
            active: ActiveField::None,
            cursor: TextCursor::default(),
            status: String::new(),
            focus: cx.focus_handle(),
        }
    }
    pub fn set_collections(&mut self, collections: Vec<Collection>, cx: &mut Context<Self>) {
        self.collections = collections;
        for index in 0..self.collections.len() {
            self.expanded.insert(format!("{index}:"));
        }
        cx.notify();
    }
    pub fn focus_handle(&self) -> gpui::FocusHandle {
        self.focus.clone()
    }
    /// Fokus field pencarian sidebar (Ctrl+F dari shell).
    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.active = ActiveField::Search;
        self.cursor = TextCursor::at_end(&self.search);
        window.focus(&self.focus, cx);
        cx.notify();
    }
    /// Fokus field import (Ctrl+O dari shell).
    pub fn focus_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.import_open = true;
        self.active = ActiveField::Import;
        self.cursor = TextCursor::at_end(&self.import_path);
        window.focus(&self.focus, cx);
        cx.notify();
    }
    pub fn clear_import_path(&mut self, cx: &mut Context<Self>) {
        self.import_path.clear();
        if self.active == ActiveField::Import {
            self.cursor = TextCursor::default();
        }
        cx.notify();
    }
    pub(crate) fn emit_changed(
        &self,
        index: usize,
        previous_name: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if let Some(collection) = self.collections.get(index) {
            cx.emit(CollectionsEvent::Changed {
                collection: Box::new(collection.clone()),
                previous_name,
            });
        }
    }
    pub(crate) fn active_text_mut(&mut self) -> Option<&mut String> {
        match self.active {
            ActiveField::Search => Some(&mut self.search),
            ActiveField::Import => Some(&mut self.import_path),
            ActiveField::Rename => Some(&mut self.rename_text),
            ActiveField::SettingsAuth => self.settings.as_mut().map(|s| &mut s.auth_text),
            ActiveField::SettingsHeaders => self.settings.as_mut().map(|s| &mut s.headers_text),
            ActiveField::SettingsVars => self.settings.as_mut().map(|s| &mut s.vars_text),
            ActiveField::SettingsPre => self.settings.as_mut().map(|s| &mut s.pre_text),
            ActiveField::SettingsPost => self.settings.as_mut().map(|s| &mut s.post_text),
            ActiveField::SettingsTests => self.settings.as_mut().map(|s| &mut s.tests_text),
            ActiveField::SettingsAssertions => {
                self.settings.as_mut().map(|s| &mut s.assertions_text)
            }
            ActiveField::SettingsDocs => self.settings.as_mut().map(|s| &mut s.docs_text),
            ActiveField::SettingsPresets => self.settings.as_mut().map(|s| &mut s.presets_text),
            ActiveField::SettingsAdvanced => self.settings.as_mut().map(|s| &mut s.advanced_text),
            ActiveField::SettingsApp => self.settings.as_mut().map(|s| &mut s.app_text),
            ActiveField::None => None,
        }
    }
}

impl ::ui::ThemedView for CollectionsView {
    fn theme_mut(&mut self) -> &mut Theme {
        &mut self.theme
    }
}

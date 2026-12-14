//! feature-runner: GUI runner collection.
//!
//! Pilih collection + request (checkbox), urutan jalan
//! (naik/turun), delay, tag include/exclude, folder, bail,
//! tests-only, data file CSV/JSON, konfigurasi tersimpan, hasil
//! live + timeline, dan tombol stop. Eksekusi di shell lewat
//! `ScriptedRunner::run_plan` (core); feature ini hanya state UI.

use std::collections::BTreeSet;

use ::ui::components::{self, ButtonVariant, TextField};
use ::ui::{apply_text_key, Icon, TextCursor, TextKeyOutcome, Theme};
use domain::models::Collection;
use domain::response_tools::TimelineEntry;
use domain::tree::normalize_tags;
use domain::RunnerConfig;
use gpui::{
    div, prelude::*, Context, EventEmitter, FocusHandle, KeyDownEvent, MouseButton, SharedString,
    Window,
};

pub enum RunnerEvent {
    /// Jalankan konfigurasi ini pada collection bernama tersebut.
    Start(Box<RunnerConfig>),
    Stop,
    /// Simpan konfigurasi (shell menulis ke session.yaml).
    SaveConfig(Box<RunnerConfig>),
}

#[derive(Clone, Copy, PartialEq)]
enum Field {
    None,
    Delay,
    IncludeTags,
    ExcludeTags,
    Folder,
    DataFile,
    ConfigName,
}

pub struct RunnerView {
    theme: Theme,
    collections: Vec<Collection>,
    collection_index: usize,
    /// Indeks request terpilih; urutan jalan = `order` tersaring.
    selected: BTreeSet<usize>,
    order: Vec<usize>,
    delay_text: String,
    include_tags_text: String,
    exclude_tags_text: String,
    folder_text: String,
    data_file_text: String,
    config_name_text: String,
    bail: bool,
    tests_only: bool,
    saved_configs: Vec<RunnerConfig>,
    running: bool,
    results: Vec<String>,
    timeline: Vec<TimelineEntry>,
    active: Field,
    cursor: TextCursor,
    focus: FocusHandle,
}

impl RunnerView {
    pub fn new(
        theme: Theme,
        collections: Vec<Collection>,
        saved_configs: Vec<RunnerConfig>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut view = Self {
            theme,
            collections,
            collection_index: 0,
            selected: BTreeSet::new(),
            order: Vec::new(),
            delay_text: "0".to_string(),
            include_tags_text: String::new(),
            exclude_tags_text: String::new(),
            folder_text: String::new(),
            data_file_text: String::new(),
            config_name_text: String::new(),
            bail: false,
            tests_only: false,
            saved_configs,
            running: false,
            results: Vec::new(),
            timeline: Vec::new(),
            active: Field::None,
            cursor: TextCursor::default(),
            focus: cx.focus_handle(),
        };
        view.reset_selection();
        view
    }

    pub fn set_collections(&mut self, collections: Vec<Collection>, cx: &mut Context<Self>) {
        self.collections = collections;
        if self.collection_index >= self.collections.len() {
            self.collection_index = 0;
        }
        self.reset_selection();
        cx.notify();
    }

    pub fn set_saved_configs(&mut self, configs: Vec<RunnerConfig>, cx: &mut Context<Self>) {
        self.saved_configs = configs;
        cx.notify();
    }

    fn reset_selection(&mut self) {
        let count = self
            .collections
            .get(self.collection_index)
            .map_or(0, |collection| collection.requests.len());
        self.selected = (0..count).collect();
        self.order = (0..count).collect();
    }

    pub fn set_running(&mut self, running: bool, cx: &mut Context<Self>) {
        self.running = running;
        cx.notify();
    }

    pub fn clear_results(&mut self, cx: &mut Context<Self>) {
        self.results.clear();
        self.timeline.clear();
        cx.notify();
    }

    /// Baris hasil live dari shell (per request selesai).
    pub fn append_result(&mut self, line: String, cx: &mut Context<Self>) {
        self.results.push(line);
        if self.results.len() > 200 {
            let excess = self.results.len() - 200;
            self.results.drain(..excess);
        }
        cx.notify();
    }

    pub fn append_timeline(&mut self, entry: TimelineEntry, cx: &mut Context<Self>) {
        self.timeline.push(entry);
        if self.timeline.len() > 200 {
            let excess = self.timeline.len() - 200;
            self.timeline.drain(..excess);
        }
        cx.notify();
    }

    fn build_config(&self) -> RunnerConfig {
        let collection = self.collections.get(self.collection_index);
        let selected = self
            .order
            .iter()
            .filter(|index| self.selected.contains(index))
            .filter_map(|index| {
                collection
                    .and_then(|c| c.requests.get(*index))
                    .map(|request| request.name.clone())
            })
            .collect();
        RunnerConfig {
            name: self.config_name_text.trim().to_string(),
            collection_name: collection.map_or_default(|c| c.name.clone()),
            selected,
            folder: self.folder_text.trim().to_string(),
            delay_ms: self.delay_text.trim().parse().unwrap_or(0),
            include_tags: normalize_tags(&self.include_tags_text),
            exclude_tags: normalize_tags(&self.exclude_tags_text),
            bail: self.bail,
            tests_only: self.tests_only,
            data_file: self.data_file_text.trim().to_string(),
        }
    }

    fn apply_config(&mut self, config: &RunnerConfig) {
        if let Some(index) = self
            .collections
            .iter()
            .position(|collection| collection.name == config.collection_name)
        {
            self.collection_index = index;
        }
        self.reset_selection();
        if !config.selected.is_empty() {
            if let Some(collection) = self.collections.get(self.collection_index) {
                let mut order = Vec::new();
                for name in &config.selected {
                    if let Some(index) = collection.requests.iter().position(|r| &r.name == name) {
                        order.push(index);
                    }
                }
                for index in 0..collection.requests.len() {
                    if !order.contains(&index) {
                        order.push(index);
                    }
                }
                self.selected = config
                    .selected
                    .iter()
                    .filter_map(|name| collection.requests.iter().position(|r| &r.name == name))
                    .collect();
                self.order = order;
            }
        }
        self.delay_text = config.delay_ms.to_string();
        self.include_tags_text = config.include_tags.join(", ");
        self.exclude_tags_text = config.exclude_tags.join(", ");
        self.folder_text.clone_from(&config.folder);
        self.data_file_text.clone_from(&config.data_file);
        self.config_name_text.clone_from(&config.name);
        self.bail = config.bail;
        self.tests_only = config.tests_only;
    }

    fn active_text_mut(&mut self) -> Option<&mut String> {
        match self.active {
            Field::Delay => Some(&mut self.delay_text),
            Field::IncludeTags => Some(&mut self.include_tags_text),
            Field::ExcludeTags => Some(&mut self.exclude_tags_text),
            Field::Folder => Some(&mut self.folder_text),
            Field::DataFile => Some(&mut self.data_file_text),
            Field::ConfigName => Some(&mut self.config_name_text),
            Field::None => None,
        }
    }

    fn field_text(&self, field: Field) -> &str {
        match field {
            Field::Delay => &self.delay_text,
            Field::IncludeTags => &self.include_tags_text,
            Field::ExcludeTags => &self.exclude_tags_text,
            Field::Folder => &self.folder_text,
            Field::DataFile => &self.data_file_text,
            Field::ConfigName => &self.config_name_text,
            Field::None => "",
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let mut cursor = self.cursor;
        let outcome = if let Some(text) = self.active_text_mut() {
            apply_text_key(text, &mut cursor, event, false, cx)
        } else {
            return;
        };
        self.cursor = cursor;
        if matches!(outcome, TextKeyOutcome::Escape | TextKeyOutcome::Submit) {
            self.active = Field::None;
        }
        cx.notify();
    }

    fn field(
        &self,
        cx: &mut Context<Self>,
        id: &'static str,
        label: &str,
        value: &str,
        field: Field,
    ) -> gpui::Div {
        let theme = self.theme;
        let is_active = self.active == field;
        let display = if is_active {
            self.cursor.render_marked(value)
        } else {
            value.to_string()
        };
        let mut spec = TextField::new(label, &display, is_active);
        spec.leading = Some(Icon::Play);
        div().w_full().min_w_0().child(
            components::outlined_text_field(&theme, id, &spec).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    this.active = field;
                    this.cursor = TextCursor::at_end(this.field_text(field));
                    window.focus(&this.focus, cx);
                    cx.notify();
                }),
            ),
        )
    }
}

impl EventEmitter<RunnerEvent> for RunnerView {}

impl Render for RunnerView {
    #[allow(clippy::too_many_lines)]
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let mut column = div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .min_w_0()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .child(components::section_title(&theme, Icon::Play, "Runner"));
        if self.collections.is_empty() {
            return components::scroll_area(
                "runner-scroll",
                640.,
                column.child(components::empty_state(
                    &theme,
                    Icon::Play,
                    "Belum ada collection",
                    "Runner menjalankan collection; buat/import dulu di sidebar.",
                )),
            );
        }
        // Pemilih collection.
        let mut collection_row = div().flex().flex_wrap().gap_1();
        for (index, collection) in self.collections.iter().enumerate() {
            collection_row = collection_row.child(
                components::filter_chip(
                    &theme,
                    format!("runner-collection-{index}"),
                    collection.name.clone(),
                    index == self.collection_index,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.collection_index = index;
                        this.reset_selection();
                        cx.notify();
                    }),
                ),
            );
        }
        column = column.child(collection_row);
        // Konfigurasi tersimpan.
        if !self.saved_configs.is_empty() {
            let mut config_row = div().flex().flex_wrap().items_center().gap_1().child(
                div()
                    .text_sm()
                    .text_color(theme.text_muted)
                    .child("Konfigurasi:"),
            );
            for (index, config) in self.saved_configs.iter().enumerate() {
                let config = config.clone();
                config_row = config_row.child(
                    components::filter_chip(
                        &theme,
                        format!("runner-config-{index}"),
                        config.name.clone(),
                        self.config_name_text == config.name,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.apply_config(&config);
                            cx.notify();
                        }),
                    ),
                );
            }
            column = column.child(config_row);
        }
        // Daftar request: checkbox + urutan naik/turun.
        if let Some(collection) = self.collections.get(self.collection_index) {
            let mut list = div().flex().flex_col().gap_1();
            for (position, request_index) in self.order.iter().enumerate() {
                let Some(request) = collection.requests.get(*request_index) else {
                    continue;
                };
                let checked = self.selected.contains(request_index);
                let request_index = *request_index;
                list = list.child(
                    div()
                        .flex()
                        .gap_1()
                        .items_center()
                        .w_full()
                        .min_w_0()
                        .px_2()
                        .py_1()
                        .rounded(gpui::px(theme.tokens().radius_chip))
                        .hover(|style| style.bg(theme.surface_container_low))
                        .child(
                            components::checkbox(
                                &theme,
                                format!("runner-check-{request_index}"),
                                checked,
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    if !this.selected.remove(&request_index) {
                                        this.selected.insert(request_index);
                                    }
                                    cx.notify();
                                }),
                            ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_sm()
                                .text_color(theme.text)
                                .child(SharedString::from(format!(
                                    "{}. {} {}{}",
                                    position + 1,
                                    request.method,
                                    request.name,
                                    if request.tags.is_empty() {
                                        String::new()
                                    } else {
                                        format!(" [{}]", request.tags.join(", "))
                                    }
                                ))),
                        )
                        .child(
                            components::icon_button_tooltip(
                                &theme,
                                format!("runner-up-{request_index}"),
                                Icon::ChevronDown,
                                "Geser naik",
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    if position > 0 {
                                        this.order.swap(position, position - 1);
                                    }
                                    cx.notify();
                                }),
                            ),
                        )
                        .child(
                            components::icon_button_tooltip(
                                &theme,
                                format!("runner-down-{request_index}"),
                                Icon::ChevronDown,
                                "Geser turun",
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    if position + 1 < this.order.len() {
                                        this.order.swap(position, position + 1);
                                    }
                                    cx.notify();
                                }),
                            ),
                        ),
                );
            }
            column = column.child(list);
        }
        column = column
            .child(self.field(
                cx,
                "runner-delay",
                "Delay antar request (ms)",
                &self.delay_text.clone(),
                Field::Delay,
            ))
            .child(self.field(
                cx,
                "runner-include-tags",
                "Tag include (koma, kosong = semua)",
                &self.include_tags_text.clone(),
                Field::IncludeTags,
            ))
            .child(self.field(
                cx,
                "runner-exclude-tags",
                "Tag exclude (koma)",
                &self.exclude_tags_text.clone(),
                Field::ExcludeTags,
            ))
            .child(self.field(
                cx,
                "runner-folder",
                "Folder (path, kosong = semua)",
                &self.folder_text.clone(),
                Field::Folder,
            ))
            .child(self.field(
                cx,
                "runner-data",
                "Data file CSV/JSON (path, opsional)",
                &self.data_file_text.clone(),
                Field::DataFile,
            ))
            .child(self.field(
                cx,
                "runner-config-name",
                "Nama konfigurasi tersimpan",
                &self.config_name_text.clone(),
                Field::ConfigName,
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        components::filter_chip(
                            &theme,
                            "runner-bail",
                            "Bail (stop saat gagal)",
                            self.bail,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.bail = !this.bail;
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        components::filter_chip(
                            &theme,
                            "runner-tests-only",
                            "Tests saja",
                            self.tests_only,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.tests_only = !this.tests_only;
                                cx.notify();
                            }),
                        ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        components::button(
                            &theme,
                            "runner-start",
                            ButtonVariant::Filled,
                            Some(Icon::Play),
                            if self.running {
                                "Berjalan…"
                            } else {
                                "Jalankan"
                            },
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                if !this.running {
                                    cx.emit(RunnerEvent::Start(Box::new(this.build_config())));
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        components::button(
                            &theme,
                            "runner-stop",
                            ButtonVariant::Outlined,
                            Some(Icon::Stop),
                            "Stop",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                cx.emit(RunnerEvent::Stop);
                                this.running = false;
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        components::button(
                            &theme,
                            "runner-save-config",
                            ButtonVariant::Tonal,
                            Some(Icon::Save),
                            "Simpan config",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                let mut config = this.build_config();
                                if config.name.is_empty() {
                                    config.name = format!("runner {}", config.collection_name);
                                    this.config_name_text.clone_from(&config.name);
                                }
                                cx.emit(RunnerEvent::SaveConfig(Box::new(config)));
                                cx.notify();
                            }),
                        ),
                    ),
            );
        if !self.results.is_empty() {
            let mut panel = components::panel(&theme)
                .flex()
                .flex_col()
                .gap_1()
                .w_full()
                .min_w_0()
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.text_muted)
                        .child("Hasil live"),
                );
            for line in self.results.iter().rev().take(50).rev() {
                panel = panel.child(
                    div()
                        .w_full()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .font_family(::ui::theme::font::MONO)
                        .text_color(theme.text)
                        .child(SharedString::from(line.clone())),
                );
            }
            column = column.child(panel);
        }
        if !self.timeline.is_empty() {
            let mut panel = components::panel(&theme)
                .flex()
                .flex_col()
                .gap_1()
                .w_full()
                .min_w_0()
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.text_muted)
                        .child("Timeline"),
                );
            for entry in self.timeline.iter().rev().take(50).rev() {
                panel = panel.child(
                    div()
                        .w_full()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .font_family(::ui::theme::font::MONO)
                        .text_color(theme.text_muted)
                        .child(SharedString::from(format!(
                            "+{} ms {} {}",
                            entry.at_ms, entry.label, entry.detail
                        ))),
                );
            }
            column = column.child(panel);
        }
        components::scroll_area("runner-scroll", 640., column)
    }
}

impl ::ui::ThemedView for RunnerView {
    fn theme_mut(&mut self) -> &mut Theme {
        &mut self.theme
    }
}

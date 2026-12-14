//! Modul: `view` (pecahan lib.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl EditorView {
    pub fn new(theme: Theme, cx: &mut Context<Self>) -> Self {
        Self {
            theme,
            name: "Request baru".to_string(),
            kind: RequestKind::Http,
            grpc: None,
            method: Method::Get,
            open_menu: None,
            menu_anchors: std::array::from_fn(|_| Rc::new(Cell::new(None))),
            tab: RequestTab::Params,
            url: "https://httpbin.org/get".to_string(),
            params_text: String::new(),
            headers_text: String::new(),
            vars_text: String::new(),
            auth_kind: AuthKind::None,
            auth_text: String::new(),
            body_kind: BodyKind::None,
            body_text: String::new(),
            pre_script_text: String::new(),
            post_script_text: String::new(),
            tests_script_text: String::new(),
            assertions_text: String::new(),
            docs_text: String::new(),
            docs_preview: false,
            tags_text: String::new(),
            settings_text: settings_to_text(&RequestSettings::default()),
            examples: Vec::new(),
            raw_content_type: "text/plain".to_string(),
            table_mode: true,
            row_edit_text: String::new(),
            row_edit_target: None,
            row_edit_cell: KvCell::Key,
            row_edit_original: String::new(),
            auth_edit: String::new(),
            auth_edit_key: None,
            url_scroll: Cell::new(0.),
            row_scroll: Cell::new(0.),
            folder: None,
            gql_schema: None,
            gql_status: "Tekan Introspection untuk memuat skema.".to_string(),
            gql_search: String::new(),
            gql_operation: GqlOperation::Query,
            gql_selected: BTreeSet::new(),
            gql_selected_type: None,
            available_vars: Vec::new(),
            active: Field::Url,
            cursor: TextCursor::at_end("https://httpbin.org/get"),
            field_bounds: std::array::from_fn(|_| Rc::new(Cell::new(None))),
            drag: None,
            dirty: false,
            focus: cx.focus_handle(),
        }
    }
    pub fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }
    pub fn title(&self) -> String {
        if self.name.is_empty() || self.name == "Request baru" {
            let host = self
                .url
                .split("://")
                .nth(1)
                .unwrap_or(&self.url)
                .split('/')
                .next()
                .unwrap_or("request");
            if host.is_empty() {
                "Request baru".to_string()
            } else {
                host.to_string()
            }
        } else {
            self.name.clone()
        }
    }
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }
    pub fn kind(&self) -> RequestKind {
        self.kind
    }
    /// Skema hasil introspection dari shell (docs + builder).
    pub fn set_graphql_schema(&mut self, schema: GqlSchema, cx: &mut Context<Self>) {
        self.gql_status = format!(
            "Skema dimuat: {} tipe, query {}.",
            schema.user_types().len(),
            schema.query_type.as_deref().unwrap_or("-")
        );
        self.gql_schema = Some(schema);
        self.tab = RequestTab::GraphQl;
        cx.notify();
    }
    pub fn set_graphql_status(&mut self, status: String, cx: &mut Context<Self>) {
        self.gql_status = status;
        cx.notify();
    }
    pub fn mark_saved(&mut self, cx: &mut Context<Self>) {
        self.dirty = false;
        cx.notify();
    }
    /// Path hasil pemilih file native dari shell: Binary = path
    /// saja, Multipart = baris `file=@path` ditambahkan.
    pub fn set_body_file_path(&mut self, path: String, cx: &mut Context<Self>) {
        if self.body_kind == BodyKind::Multipart {
            if !self.body_text.is_empty() && !self.body_text.ends_with('\n') {
                self.body_text.push('\n');
            }
            self.body_text.push_str("file=@");
            self.body_text.push_str(&path);
        } else {
            self.body_kind = BodyKind::Binary;
            self.body_text = path;
        }
        self.tab = RequestTab::Body;
        self.active = Field::Body;
        self.cursor = TextCursor::at_end(&self.body_text);
        self.dirty = true;
        cx.emit(EditorEvent::Changed);
        cx.notify();
    }
    /// Teks mentah satu field (tanpa penanda kursor; seleksi +
    /// bar kursor digambar renderer dari spec `TextField`).
    pub(crate) fn field_text(&self, field: Field) -> &str {
        match field {
            Field::Url => &self.url,
            Field::Params => &self.params_text,
            Field::Headers => &self.headers_text,
            Field::Vars => &self.vars_text,
            Field::Auth => &self.auth_text,
            Field::Body => &self.body_text,
            Field::PreScript => &self.pre_script_text,
            Field::PostScript => &self.post_script_text,
            Field::TestsScript => &self.tests_script_text,
            Field::Assertions => &self.assertions_text,
            Field::GraphQlSearch => &self.gql_search,
            Field::Docs => &self.docs_text,
            Field::Tags => &self.tags_text,
            Field::SettingsText => &self.settings_text,
            Field::RowEdit => &self.row_edit_text,
            Field::RawContentType => &self.raw_content_type,
            Field::AuthKey(_) => &self.auth_edit,
        }
    }
    /// Daftar variabel aktif (nama, `preview_nilai`) dari shell untuk
    /// autocomplete & preview `{{variabel}}` di URL dan field kode.
    pub fn set_available_vars(&mut self, vars: Vec<(String, String)>, cx: &mut Context<Self>) {
        self.available_vars = vars;
        cx.notify();
    }

    /// Prettify body JSON/XML (Alt+Shift+F dari shell).
    pub fn prettify_body(&mut self, cx: &mut Context<Self>) {
        self.body_text = match self.body_kind {
            BodyKind::Json | BodyKind::Raw | BodyKind::GraphQl => {
                serde_json::from_str::<serde_json::Value>(&self.body_text)
                    .and_then(|value| serde_json::to_string_pretty(&value))
                    .unwrap_or_else(|_| self.body_text.clone())
            }
            BodyKind::Xml | BodyKind::Soap => prettify_xml(&self.body_text),
            _ => self.body_text.clone(),
        };
        self.dirty = true;
        cx.notify();
    }
    pub fn examples(&self) -> Vec<ResponseExample> {
        self.examples.clone()
    }
    /// Tambah/ganti example (dari panel response Bookmark/Simpan).
    pub fn add_example(&mut self, example: ResponseExample, cx: &mut Context<Self>) {
        if let Some(existing) = self
            .examples
            .iter_mut()
            .find(|candidate| candidate.name == example.name)
        {
            *existing = example;
        } else {
            self.examples.push(example);
        }
        self.dirty = true;
        cx.notify();
    }
    /// Muat request dari collection/history ke editor.
    pub fn load_request(&mut self, request: &ApiRequest, cx: &mut Context<Self>) {
        self.name.clone_from(&request.name);
        self.kind = request.kind;
        self.grpc.clone_from(&request.grpc);
        self.method = request.method;
        let (base, url_params) = split_query(&request.url);
        self.url = base;
        let params = if request.query_params.is_empty() {
            url_params
        } else {
            request.query_params.clone()
        };
        self.params_text = params
            .iter()
            .map(|p| {
                if p.enabled {
                    format!("{}={}", p.key, p.value)
                } else {
                    format!("# {}={}", p.key, p.value)
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        self.headers_text = request
            .headers
            .iter()
            .map(|h| format!("{}: {}", h.name, h.value))
            .collect::<Vec<_>>()
            .join("\n");
        self.auth_kind = AuthKind::from_auth(&request.auth);
        self.auth_text = auth_to_lines(&request.auth);
        self.body_kind = match &request.body {
            RequestBody::None => BodyKind::None,
            RequestBody::Json(_) => BodyKind::Json,
            RequestBody::Raw { .. } => BodyKind::Raw,
            RequestBody::FormUrlEncoded(_) => BodyKind::Form,
            RequestBody::Multipart(_) => BodyKind::Multipart,
            RequestBody::GraphQl { .. } => BodyKind::GraphQl,
            RequestBody::Xml(_) => BodyKind::Xml,
            RequestBody::Soap { .. } => BodyKind::Soap,
            RequestBody::Sparql(_) => BodyKind::Sparql,
            RequestBody::Binary { .. } => BodyKind::Binary,
        };
        self.raw_content_type = match &request.body {
            RequestBody::Raw { content_type, .. } | RequestBody::Binary { content_type, .. } => {
                content_type.clone()
            }
            _ => "text/plain".to_string(),
        };
        self.body_text = request.body.editor_text();
        let (vars_text, pre_script) = split_pre_request_script(&request.pre_request_script);
        self.vars_text = vars_text;
        self.pre_script_text = pre_script;
        self.post_script_text
            .clone_from(&request.post_response_script);
        self.tests_script_text.clone_from(&request.tests_script);
        self.assertions_text = domain::assertions_to_lines(&request.assertions);
        self.folder.clone_from(&request.folder);
        self.docs_text.clone_from(&request.docs);
        self.tags_text = request.tags.join(", ");
        self.settings_text = settings_to_text(&request.settings);
        self.examples.clone_from(&request.examples);
        self.row_edit_target = None;
        self.auth_edit.clear();
        self.auth_edit_key = None;
        self.url_scroll.set(0.);
        self.row_scroll.set(0.);
        if self.kind != RequestKind::GraphQl && self.tab == RequestTab::GraphQl {
            self.tab = RequestTab::Params;
        }
        self.active = Field::Url;
        self.cursor = TextCursor::at_end(&self.url);
        self.dirty = false;
        cx.notify();
    }
}

impl ::ui::ThemedView for EditorView {
    fn theme_mut(&mut self) -> &mut Theme {
        &mut self.theme
    }
}

//! Modul: `ai` (pecahan main.rs tahap 2, mekanis).

#[allow(clippy::wildcard_imports)] // modul internal satu crate, pecahan mekanis
use crate::*;

impl Shell {
    /// Satu pintu intent layar AI (Voyager `ScreenModel` intent).
    pub(crate) fn dispatch_ai(&mut self, intent: AiIntent, cx: &mut Context<Self>) {
        match intent {
            AiIntent::Send(kind) => self.ai_send(kind, cx),
            AiIntent::Test => self.ai_test(cx),
            AiIntent::ApplyCode => self.ai_apply_code(cx),
        }
    }

    pub(crate) fn ai_provider(&self) -> domain::AiProvider {
        domain::AiProvider {
            endpoint: self.ai.endpoint_text.trim().to_string(),
            model: self.ai.model_text.trim().to_string(),
            api_key: self.ai.api_key_text.trim().to_string(),
        }
    }
    pub(crate) fn ai_test(&mut self, cx: &mut Context<Self>) {
        self.apply_settings_texts();
        let provider = self.ai_provider();
        self.ai.status = "menguji koneksi AI...".to_string();
        cx.notify();
        let entity = cx.entity().clone();
        cx.spawn(async move |_, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { nyawit_core::test_connection_blocking(&provider) })
                .await;
            let () = entity.update(cx, |this, cx| {
                this.ai.status = match result {
                    Ok(count) => format!(
                        "koneksi AI ok ({} model dilaporkan, key {})",
                        count,
                        domain::mask_secret(&this.settings.ai_api_key)
                    ),
                    Err(error) => format!("tes AI gagal: {error}"),
                };
                this.push_log(&this.ai.status.clone());
                cx.notify();
            });
        })
        .detach();
    }
    /// Chat/generate/inline-assist AI di thread latar.
    /// `kind`: chat | generate | explain | fix.
    #[allow(clippy::too_many_lines)]
    pub(crate) fn ai_send(&mut self, kind: &str, cx: &mut Context<Self>) {
        self.apply_settings_texts();
        let provider = self.ai_provider();
        if !provider.is_configured() {
            self.ai.status = "isi endpoint + model AI di Preferences > AI dulu".to_string();
            self.overlays.open(Overlay::Settings);
            self.settings_ui.pref_section = PrefSection::Ai;
            cx.notify();
            return;
        }
        let input = self.ai.input.trim().to_string();
        let active_request = self
            .workbench
            .tabs
            .items
            .get(self.workbench.tabs.active)
            .map(|tab| tab.editor.read(cx).build_request());
        let script = active_request.as_ref().map_or_else(String::new, |request| {
            if !request.tests_script.trim().is_empty() {
                request.tests_script.clone()
            } else if !request.post_response_script.trim().is_empty() {
                request.post_response_script.clone()
            } else {
                request.pre_request_script.clone()
            }
        });
        let messages = match kind {
            "generate" => {
                if input.is_empty() {
                    self.ai.status = "tulis prompt generate script dulu".to_string();
                    cx.notify();
                    return;
                }
                self.ai
                    .chat
                    .push(domain::AiMessage::user(format!("Generate script: {input}")));
                let context = active_request.as_ref().map_or_else(String::new, |request| {
                    format!("{} {} {}", request.method, request.url, request.name)
                });
                domain::generate_script_messages(&input, &context)
            }
            "explain" => {
                if script.trim().is_empty() {
                    self.ai.status = "script tab aktif kosong".to_string();
                    cx.notify();
                    return;
                }
                self.ai
                    .chat
                    .push(domain::AiMessage::user("Jelaskan script tab aktif"));
                domain::explain_script_messages(&script)
            }
            "fix" => {
                if script.trim().is_empty() {
                    self.ai.status = "script tab aktif kosong".to_string();
                    cx.notify();
                    return;
                }
                self.ai
                    .chat
                    .push(domain::AiMessage::user("Perbaiki script tab aktif"));
                domain::fix_script_messages(
                    &script,
                    if input.is_empty() {
                        "perbaiki agar jalan"
                    } else {
                        &input
                    },
                )
            }
            _ => {
                if input.is_empty() {
                    return;
                }
                let history = self.ai.chat.clone();
                self.ai.chat.push(domain::AiMessage::user(input.clone()));
                domain::chat_messages(&history, &input)
            }
        };
        self.ai.input.clear();
        self.ai.status = "AI berpikir...".to_string();
        self.push_log(&format!(
            "AI {kind} ke {} model {}",
            provider.endpoint, provider.model
        ));
        cx.notify();
        let entity = cx.entity().clone();
        cx.spawn(async move |_, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { nyawit_core::chat_completion_blocking(&provider, &messages) })
                .await;
            let () = entity.update(cx, |this, cx| {
                match result {
                    Ok(reply) => {
                        this.ai.chat.push(domain::AiMessage::assistant(reply));
                        this.ai.status = "selesai".to_string();
                    }
                    Err(error) => {
                        this.ai.status = format!("AI gagal: {error}");
                        this.push_log(&this.ai.status.clone());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    /// Terapkan blok kode balasan AI terakhir ke script
    /// post-response tab aktif (generate/fix).
    pub(crate) fn ai_apply_code(&mut self, cx: &mut Context<Self>) {
        let Some(reply) = self
            .ai
            .chat
            .iter()
            .rev()
            .find(|message| message.role == domain::AiRole::Assistant)
            .map(|message| message.content.clone())
        else {
            self.ai.status = "belum ada balasan AI".to_string();
            cx.notify();
            return;
        };
        let code = domain::extract_code_block(&reply);
        if let Some(tab) = self.workbench.tabs.items.get(self.workbench.tabs.active) {
            let editor = tab.editor.clone();
            let mut request = editor.read(cx).build_request();
            request.post_response_script = code;
            editor.update(cx, |editor, cx| editor.load_request(&request, cx));
            self.ai.status = "kode AI diterapkan ke post-response script tab aktif".to_string();
            self.push_log("kode AI diterapkan ke script tab aktif");
        }
        cx.notify();
    }
}

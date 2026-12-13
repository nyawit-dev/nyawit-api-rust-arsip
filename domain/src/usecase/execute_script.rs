//! `ExecuteScriptUseCase`: jalankan satu script `bru.*` lewat
//! contract `ScriptEngine` (implementasi `QuickJS` di core).

use crate::contract::ScriptEngine;
use crate::model::models::{ApiRequest, ApiResponse};
use crate::model::scripting::{ScriptHost, ScriptOutcome, ScriptPhase, ScriptState};

#[derive(Debug, Clone)]
pub struct ExecuteScriptUseCase<E: ScriptEngine> {
    engine: E,
}

impl<E: ScriptEngine> ExecuteScriptUseCase<E> {
    pub fn new(engine: E) -> Self {
        Self { engine }
    }

    pub fn engine(&self) -> &E {
        &self.engine
    }

    pub fn execute(
        &self,
        script: &str,
        phase: ScriptPhase,
        request: &mut ApiRequest,
        response: Option<&ApiResponse>,
        state: &mut ScriptState,
        host: &ScriptHost,
    ) -> ScriptOutcome {
        if script.trim().is_empty() {
            return ScriptOutcome::default();
        }
        self.engine
            .execute(script, phase, request, response, state, host)
    }
}

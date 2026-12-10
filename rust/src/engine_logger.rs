//! Godot's native logger forwards engine diagnostics into the current local session.
use crate::diagnostics::DiagnosticLog;
use godot::classes::{ILogger, Logger, ScriptBacktrace};
use godot::prelude::*;
use serde_json::json;

#[derive(GodotClass)]
#[class(base=Logger)]
pub struct DemoEngineLogger {
    base: Base<Logger>,
    sink: Option<DiagnosticLog>,
}
fn bounded(value: GString) -> String {
    value.to_string().chars().take(16_384).collect()
}
#[godot_api]
impl ILogger for DemoEngineLogger {
    fn init(base: Base<Logger>) -> Self {
        Self { base, sink: None }
    }
    fn log_message(&mut self, message: GString, error: bool) {
        if let Some(sink) = &self.sink {
            let message = bounded(message);
            if !message.trim().is_empty() {
                sink.record(
                    if error { "ERROR" } else { "INFO" },
                    "engine.message",
                    json!({"stderr":error,"message":message}),
                );
            }
        }
    }
    fn log_error(
        &mut self,
        function: GString,
        file: GString,
        line: i32,
        code: GString,
        rationale: GString,
        editor_notify: bool,
        error_type: i32,
        script_backtraces: Array<Gd<ScriptBacktrace>>,
    ) {
        if let Some(sink) = &self.sink {
            let traces: Vec<_> = script_backtraces
                .iter_shared()
                .take(8)
                .map(|b| bounded(b.format()))
                .collect();
            sink.record(if error_type==godot::classes::logger::ErrorType::WARNING.ord(){"WARN"}else{"ERROR"},"engine.error",json!({
                "function":bounded(function),"file":bounded(file),"line":line,"code":bounded(code),"message":bounded(rationale),
                "error_type":error_type,"editor_notify":editor_notify,"script_backtraces":traces
            }));
        }
        // Never print/log through Godot from a Logger callback (would recurse).
    }
}
impl DemoEngineLogger {
    pub fn attach(&mut self, sink: DiagnosticLog) {
        self.sink = Some(sink);
    }
}

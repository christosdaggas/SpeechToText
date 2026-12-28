//! Session diagnostics contain operational metadata only, never speech or paths.
use serde::Serialize;
use std::sync::Mutex;

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct RunDiagnostics {
    pub(crate) backend: String,
    pub(crate) model: String,
    pub(crate) compute: String,
    pub(crate) queue_ms: f64,
    pub(crate) prepare_ms: f64,
    pub(crate) model_load_ms: f64,
    pub(crate) inference_ms: f64,
    pub(crate) duration_secs: f32,
}

static LAST: Mutex<Option<RunDiagnostics>> = Mutex::new(None);

pub(crate) fn record(run: &RunDiagnostics) {
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some(run.clone());
}

pub(crate) fn latest() -> Option<RunDiagnostics> {
    LAST.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub(crate) fn milliseconds(started: std::time::Instant) -> f64 {
    started.elapsed().as_secs_f64() * 1000.0
}

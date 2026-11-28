//! Console logger: Error level only, standard output (L3 §12).
//!
//! Lines look like `2026-11-27T21:05:00.123+07:00 ERROR [STORAGE_CORRUPT] ...`.
//! Callers must never pass prompts, AI responses or secrets (see `AppError`).

use std::io::Write;

use ai4wardman_domain::AppError;
use chrono::{Local, SecondsFormat};
use log::{Level, LevelFilter, Log, Metadata, Record};

struct ErrorOnlyConsoleLogger;

impl Log for ErrorOnlyConsoleLogger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= Level::Error
    }

    fn log(&self, record: &Record) {
        if self.enabled(record.metadata()) {
            let timestamp = Local::now().to_rfc3339_opts(SecondsFormat::Millis, false);
            let mut stdout = std::io::stdout().lock();
            let _ = writeln!(stdout, "{timestamp} ERROR {}", record.args());
        }
    }

    fn flush(&self) {
        let _ = std::io::stdout().flush();
    }
}

static LOGGER: ErrorOnlyConsoleLogger = ErrorOnlyConsoleLogger;

/// Installs the global logger. Safe to call more than once.
pub fn init_error_logger() {
    if log::set_logger(&LOGGER).is_ok() {
        log::set_max_level(LevelFilter::Error);
    }
}

pub fn log_app_error(error: &AppError) {
    log::error!("{error}");
}

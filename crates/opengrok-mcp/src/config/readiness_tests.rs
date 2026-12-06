// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Maxim Krutovercev (RD2W) <mkrutovercev@yandex.ru>

//! Readiness configuration tests.

use std::io;
use std::sync::{Arc, Mutex};

use tracing_subscriber::fmt::MakeWriter;

use super::*;

static ENV_LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone)]
struct BufferWriter(Arc<Mutex<Vec<u8>>>);

impl io::Write for BufferWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for BufferWriter {
    type Writer = Self;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

#[test]
fn env_override_ready_timeout() {
    let _lock = ENV_LOCK.lock().unwrap();
    unsafe { std::env::set_var("MCP_READY_TIMEOUT_SECS", "7") };

    let mut config = Config::default();
    config.apply_env_overrides();

    assert_eq!(config.transport.ready_timeout_secs, 7);

    unsafe { std::env::remove_var("MCP_READY_TIMEOUT_SECS") };
}

#[test]
fn invalid_ready_timeout_keeps_default_and_warns() {
    let _lock = ENV_LOCK.lock().unwrap();
    let buffer = Arc::new(Mutex::new(Vec::new()));
    let subscriber = tracing_subscriber::fmt()
        .with_writer(BufferWriter(Arc::clone(&buffer)))
        .with_ansi(false)
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);

    unsafe { std::env::set_var("MCP_READY_TIMEOUT_SECS", "two") };
    let mut config = Config::default();
    config.apply_env_overrides();
    unsafe { std::env::remove_var("MCP_READY_TIMEOUT_SECS") };

    assert_eq!(config.transport.ready_timeout_secs, 2);

    let logs = String::from_utf8(buffer.lock().unwrap().clone()).unwrap();
    assert!(logs.contains("MCP_READY_TIMEOUT_SECS"), "logs: {logs}");
    assert!(logs.contains("invalid"), "logs: {logs}");
}

#[test]
fn validate_rejects_zero_ready_timeout() {
    let config = Config {
        opengrok: OpengrokConfig {
            base_url: "http://localhost:8080".into(),
            ..Default::default()
        },
        transport: TransportConfig {
            ready_timeout_secs: 0,
            ..Default::default()
        },
        ..Default::default()
    };

    assert!(matches!(config.validate(), Err(ConfigError::Validation(_))));
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Maxim Krutovercev (RD2W) <mkrutovercev@yandex.ru>

//! Readiness configuration tests.

use super::*;

#[test]
fn env_override_ready_timeout() {
    unsafe { std::env::set_var("MCP_READY_TIMEOUT_SECS", "7") };

    let mut config = Config::default();
    config.apply_env_overrides();

    assert_eq!(config.transport.ready_timeout_secs, 7);

    unsafe { std::env::remove_var("MCP_READY_TIMEOUT_SECS") };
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

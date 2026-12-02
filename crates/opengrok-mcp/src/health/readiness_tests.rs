// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Maxim Krutovercev (RD2W) <mkrutovercev@yandex.ru>

//! Readiness handler tests.

use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use opengrok_core::application::{OpengrokService, ServiceConfig};
use opengrok_core::domain::MockOpengrokRepository;

use super::{ReadyState, ready_handler};

fn ready_state(
    repo: Arc<MockOpengrokRepository>,
    timeout: Duration,
) -> ReadyState<MockOpengrokRepository> {
    ReadyState {
        service: Arc::new(OpengrokService::from_arc(repo, ServiceConfig::default())),
        timeout,
    }
}

#[tokio::test]
async fn ready_returns_real_data() {
    let repo = Arc::new(MockOpengrokRepository::new());
    repo.set_ping_alive(true);
    repo.set_version("1.14.11".into());
    repo.set_index_time("2026-07-25T02:16:48+00:00".into());

    let (status, Json(body)) =
        ready_handler(State(ready_state(repo, Duration::from_secs(2)))).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ready");
    assert_eq!(body["opengrok"]["reachable"], true);
    assert_eq!(body["opengrok"]["version"], "1.14.11");
    assert_eq!(body["opengrok"]["index_time"], "2026-07-25T02:16:48+00:00");
}

#[tokio::test]
async fn ready_returns_503_when_opengrok_down() {
    let repo = Arc::new(MockOpengrokRepository::new());
    repo.set_ping_alive(false);

    let (status, Json(body)) =
        ready_handler(State(ready_state(repo, Duration::from_secs(2)))).await;

    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["status"], "not_ready");
    assert_eq!(body["opengrok"]["reachable"], false);
    assert!(body["opengrok"]["version"].is_null());
    assert!(body["opengrok"]["index_time"].is_null());
}

#[tokio::test]
async fn ready_tolerates_metadata_failure() {
    let repo = Arc::new(MockOpengrokRepository::new());
    repo.set_ping_alive(true);
    repo.set_version("1.14.11".into());

    let (status, Json(body)) =
        ready_handler(State(ready_state(repo, Duration::from_secs(2)))).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ready");
    assert_eq!(body["opengrok"]["reachable"], true);
    assert_eq!(body["opengrok"]["version"], "1.14.11");
    assert!(body["opengrok"]["index_time"].is_null());
    assert!(!body.to_string().contains("not yet implemented"));
}

#[tokio::test]
async fn ready_returns_503_on_ping_timeout() {
    let repo = Arc::new(MockOpengrokRepository::new());
    repo.set_ping_delay(Duration::from_secs(5));

    let (status, Json(body)) =
        ready_handler(State(ready_state(repo, Duration::from_millis(20)))).await;

    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["status"], "not_ready");
    assert_eq!(body["opengrok"]["reachable"], false);
}

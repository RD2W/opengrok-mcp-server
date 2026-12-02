// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Maxim Krutovercev (RD2W) <mkrutovercev@yandex.ru>

//! Readiness routing tests.

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::routing::get;
use opengrok_core::application::{OpengrokService, ServiceConfig};
use opengrok_core::domain::MockOpengrokRepository;
use tower::ServiceExt;

use super::build_app;
use crate::health::ReadyState;

fn test_ready_state(repo: Arc<MockOpengrokRepository>) -> ReadyState<MockOpengrokRepository> {
    ReadyState {
        service: Arc::new(OpengrokService::from_arc(repo, ServiceConfig::default())),
        timeout: Duration::from_secs(2),
    }
}

#[tokio::test]
async fn ready_returns_503_when_opengrok_down() {
    let repo = Arc::new(MockOpengrokRepository::new());
    repo.set_ping_alive(false);
    let app = build_app(
        Router::new(),
        "/healthz",
        "/readyz",
        "/metrics",
        "",
        test_ready_state(repo),
    );

    let response = app
        .oneshot(
            Request::builder()
                .uri("/readyz")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);

    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["status"], "not_ready");
    assert_eq!(json["opengrok"]["reachable"], false);
}

#[tokio::test]
async fn ready_stays_public_with_token_auth() {
    let repo = Arc::new(MockOpengrokRepository::new());
    let app = build_app(
        Router::new().route("/mcp", get(|| async { "ok" })),
        "/healthz",
        "/readyz",
        "/metrics",
        "secret",
        test_ready_state(repo),
    );

    let response = app
        .oneshot(
            Request::builder()
                .uri("/readyz")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

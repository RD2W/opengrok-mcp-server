// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Maxim Krutovercev (RD2W) <mkrutovercev@yandex.ru>

//! Readiness probe tests.

use std::sync::Arc;
use std::time::Duration;

use super::*;

fn test_service() -> (
    OpengrokService<MockOpengrokRepository>,
    Arc<MockOpengrokRepository>,
) {
    let repo = Arc::new(MockOpengrokRepository::new());
    let service = OpengrokService::from_arc(repo.clone(), ServiceConfig::default());
    (service, repo)
}

#[tokio::test]
async fn readiness_returns_data_when_healthy() {
    let (svc, repo) = test_service();
    repo.set_ping_alive(true);
    repo.set_version("1.14.11".into());
    repo.set_index_time("2026-07-25T02:16:48+00:00".into());

    let readiness = svc.readiness(Duration::from_secs(2)).await;

    assert_eq!(
        readiness,
        Readiness {
            reachable: true,
            version: Some("1.14.11".into()),
            index_time: Some("2026-07-25T02:16:48+00:00".into()),
        }
    );
}

#[tokio::test]
async fn readiness_unreachable_when_ping_fails() {
    let (svc, repo) = test_service();
    repo.set_ping_alive(false);
    repo.set_version("1.14.11".into());
    repo.set_index_time("2026-07-25T02:16:48+00:00".into());

    assert_eq!(
        svc.readiness(Duration::from_secs(2)).await,
        Readiness::unreachable()
    );
}

#[tokio::test]
async fn readiness_tolerates_partial_metadata_failure() {
    let (svc, repo) = test_service();
    repo.set_ping_alive(true);
    repo.set_version("1.14.11".into());

    let readiness = svc.readiness(Duration::from_secs(2)).await;

    assert_eq!(
        readiness,
        Readiness {
            reachable: true,
            version: Some("1.14.11".into()),
            index_time: None,
        }
    );
}

#[tokio::test]
async fn readiness_metadata_timeout_nulls_only_slow_field() {
    let (svc, repo) = test_service();
    repo.set_ping_alive(true);
    repo.set_version_delay(Duration::from_secs(5));
    repo.set_version("1.14.11".into());
    repo.set_index_time("2026-07-25T02:16:48+00:00".into());

    let readiness = svc.readiness(Duration::from_millis(200)).await;

    assert!(readiness.reachable);
    assert_eq!(readiness.version, None);
    assert_eq!(
        readiness.index_time.as_deref(),
        Some("2026-07-25T02:16:48+00:00")
    );
}

#[tokio::test]
async fn readiness_ping_timeout_returns_unreachable() {
    let (svc, repo) = test_service();
    repo.set_ping_delay(Duration::from_secs(5));

    let readiness = svc.readiness(Duration::from_millis(20)).await;

    assert_eq!(readiness, Readiness::unreachable());
}

#[tokio::test]
async fn readiness_ignores_rate_limit() {
    let (svc, repo) = test_service();
    let svc = svc.with_rate_limit(1, 1);
    repo.set_ping_alive(true);

    // Consume the only token in the bucket.
    svc.health_check().await.unwrap();

    let result = tokio::time::timeout(
        Duration::from_millis(200),
        svc.readiness(Duration::from_secs(1)),
    )
    .await;

    assert!(
        result.is_ok(),
        "readiness must not wait for a rate-limit token"
    );
    assert!(result.unwrap().reachable);
}

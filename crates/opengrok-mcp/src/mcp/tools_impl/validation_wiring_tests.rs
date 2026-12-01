// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Maxim Krutovercev (RD2W) <mkrutovercev@yandex.ru>

//! Tests proving handlers validate arguments before calling the service.

use std::sync::Arc;

use opengrok_core::application::{OpengrokService, ServiceConfig};
use opengrok_core::domain::{MockOpengrokRepository, SearchResults};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock};

use crate::mcp::OpengrokServer;
use crate::mcp::tools::{
    GetHistoryParams, GetRepoPropertyParams, ListDirectoryParams, SearchCodeParams,
};

/// Extracts the text of the first content block.
fn text_of(result: &CallToolResult) -> String {
    match &result.content[0] {
        ContentBlock::Text(t) => t.text.clone(),
        _ => panic!("expected a text content block"),
    }
}

/// Builds an empty, successful search response.
fn empty_search_results() -> SearchResults {
    SearchResults {
        result_count: 0,
        start_document: 0,
        end_document: 0,
        duration_ms: 1,
        hits_by_file: vec![],
    }
}

fn search_code_params(query: &str, project: Option<&str>) -> Parameters<SearchCodeParams> {
    Parameters(SearchCodeParams {
        query: query.to_string(),
        project: project.map(str::to_string),
        max_results: 25,
    })
}

#[tokio::test]
async fn invalid_search_does_not_reach_the_repository() {
    let mock = Arc::new(MockOpengrokRepository::new());
    let service = OpengrokService::from_arc(mock.clone(), ServiceConfig::default());
    let server = OpengrokServer::new(service);

    let result = super::search::search_code(&server, search_code_params("   ", None)).await;

    assert_eq!(result.is_error, Some(true));
    assert!(text_of(&result).contains("invalid argument 'query'"));
    assert_eq!(mock.search_call_count(), 0);
}

#[tokio::test]
async fn valid_search_still_reaches_the_repository() {
    let mock = Arc::new(MockOpengrokRepository::new());
    mock.push_ok_search(empty_search_results());
    let service = OpengrokService::from_arc(mock.clone(), ServiceConfig::default());
    let server = OpengrokServer::new(service);

    let result = super::search::search_code(&server, search_code_params("x", None)).await;

    assert_ne!(result.is_error, Some(true));
    assert_eq!(mock.search_call_count(), 1);
}

#[tokio::test]
async fn blank_optional_project_means_all_projects() {
    let mock = Arc::new(MockOpengrokRepository::new());
    mock.push_ok_search(empty_search_results());
    let service = OpengrokService::from_arc(mock.clone(), ServiceConfig::default());
    let server = OpengrokServer::new(service);

    let result = super::search::search_code(&server, search_code_params("x", Some("  "))).await;

    assert_ne!(result.is_error, Some(true));
    assert!(mock.last_search_request().unwrap().projects.is_empty());
}

#[tokio::test]
async fn padded_optional_project_is_trimmed() {
    let mock = Arc::new(MockOpengrokRepository::new());
    mock.push_ok_search(empty_search_results());
    let service = OpengrokService::from_arc(mock.clone(), ServiceConfig::default());
    let server = OpengrokServer::new(service);

    let result =
        super::search::search_code(&server, search_code_params("x", Some(" sample-project ")))
            .await;

    assert_ne!(result.is_error, Some(true));
    assert_eq!(
        mock.last_search_request().unwrap().projects,
        vec!["sample-project"]
    );
}

#[tokio::test]
async fn invalid_directory_path_is_rejected_before_the_service() {
    let mock = Arc::new(MockOpengrokRepository::new());
    let service = OpengrokService::from_arc(mock.clone(), ServiceConfig::default());
    let server = OpengrokServer::new(service);

    let result = super::content::list_directory(
        &server,
        Parameters(ListDirectoryParams {
            path: "relative/path".into(),
        }),
    )
    .await;

    assert_eq!(result.is_error, Some(true));
    assert!(text_of(&result).contains("invalid argument 'path': must start with '/'"));
}

#[tokio::test]
async fn invalid_history_path_is_rejected_before_the_service() {
    let mock = Arc::new(MockOpengrokRepository::new());
    let service = OpengrokService::from_arc(mock.clone(), ServiceConfig::default());
    let server = OpengrokServer::new(service);

    let result = super::history::get_history(
        &server,
        Parameters(GetHistoryParams {
            path: "/".into(),
            start: None,
            max: None,
            with_files: None,
        }),
    )
    .await;

    assert_eq!(result.is_error, Some(true));
    assert!(text_of(&result).contains("invalid argument 'path': must not be the source root"));
}

#[tokio::test]
async fn invalid_repo_property_field_is_rejected_before_the_service() {
    let mock = Arc::new(MockOpengrokRepository::new());
    let service = OpengrokService::from_arc(mock.clone(), ServiceConfig::default());
    let server = OpengrokServer::new(service);

    let result = super::metadata::get_repo_property(
        &server,
        Parameters(GetRepoPropertyParams {
            field: "owner".into(),
            repository: "/sample-project/repo".into(),
        }),
    )
    .await;

    assert_eq!(result.is_error, Some(true));
    assert!(text_of(&result).contains(
        "invalid argument 'field': must be one of: \
         type, branch, working, remote, parent, currentVersion, historyEnabled"
    ));
}

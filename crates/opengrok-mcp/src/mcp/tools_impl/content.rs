// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Maxim Krutovercev (RD2W) <mkrutovercev@yandex.ru>

//! Content and suggest tool handlers.

use opengrok_core::domain::{OpengrokRepository, SuggestRequest};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;

use crate::health::metrics;
use crate::mcp::OpengrokServer;
use crate::mcp::tools::*;
use crate::mcp::validation::Validate;

pub async fn suggest<R: OpengrokRepository + Send + Sync + 'static>(
    server: &OpengrokServer<R>,
    Parameters(params): Parameters<SuggestParams>,
) -> CallToolResult {
    metrics().record_tool_call();
    if let Err(message) = params.validate() {
        metrics().record_tool_error();
        return OpengrokServer::<R>::error_result(message);
    }
    let req = SuggestRequest {
        projects: vec![params.project],
        field: params.field,
        caret: params.caret,
        full: params.full,
        defs: params.defs,
        refs: params.refs,
        path: params.path,
        hist: None,
        file_type: params.file_type,
    };
    super::service_result::<R>(server.service.suggest(req).await)
}

pub async fn get_file_content<R: OpengrokRepository + Send + Sync + 'static>(
    server: &OpengrokServer<R>,
    Parameters(params): Parameters<GetFileContentParams>,
) -> CallToolResult {
    metrics().record_tool_call();
    if let Err(message) = params.validate() {
        metrics().record_tool_error();
        return OpengrokServer::<R>::error_result(message);
    }
    super::service_result::<R>(
        server
            .service
            .get_file_content(&params.project, &params.path)
            .await
            .map(|file| file.text),
    )
}

pub async fn get_file_definitions<R: OpengrokRepository + Send + Sync + 'static>(
    server: &OpengrokServer<R>,
    Parameters(params): Parameters<GetFileDefinitionsParams>,
) -> CallToolResult {
    metrics().record_tool_call();
    if let Err(message) = params.validate() {
        metrics().record_tool_error();
        return OpengrokServer::<R>::error_result(message);
    }
    super::service_result::<R>(server.service.get_file_definitions(&params.path).await)
}

pub async fn get_file_genre<R: OpengrokRepository + Send + Sync + 'static>(
    server: &OpengrokServer<R>,
    Parameters(params): Parameters<GetFileGenreParams>,
) -> CallToolResult {
    metrics().record_tool_call();
    if let Err(message) = params.validate() {
        metrics().record_tool_error();
        return OpengrokServer::<R>::error_result(message);
    }
    super::service_result::<R>(
        server
            .service
            .get_file_genre(&params.path)
            .await
            .map(|genre| format!("{genre:?}")),
    )
}

pub async fn list_directory<R: OpengrokRepository + Send + Sync + 'static>(
    server: &OpengrokServer<R>,
    Parameters(params): Parameters<ListDirectoryParams>,
) -> CallToolResult {
    metrics().record_tool_call();
    if let Err(message) = params.validate() {
        metrics().record_tool_error();
        return OpengrokServer::<R>::error_result(message);
    }
    super::service_result::<R>(server.service.list_directory(&params.path).await)
}

pub async fn list_project_files<R: OpengrokRepository + Send + Sync + 'static>(
    server: &OpengrokServer<R>,
    Parameters(params): Parameters<ListProjectFilesParams>,
) -> CallToolResult {
    metrics().record_tool_call();
    if let Err(message) = params.validate() {
        metrics().record_tool_error();
        return OpengrokServer::<R>::error_result(message);
    }
    let path = format!(
        "/{}/{}",
        params.project,
        params.path.trim_start_matches('/')
    );
    super::service_result::<R>(server.service.list_directory(&path).await)
}

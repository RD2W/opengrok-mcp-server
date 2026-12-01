pub mod content;
pub mod history;
pub mod metadata;
pub mod search;
pub mod system;

#[cfg(test)]
mod validation_wiring_tests;

use opengrok_core::domain::{DomainError, OpengrokRepository};
use rmcp::model::CallToolResult;

use crate::health::metrics;
use crate::mcp::OpengrokServer;
use crate::mcp::validation::Validate;

/// Validates handler parameters before a request is built.
///
/// Returns the tool error result when validation fails, after recording the
/// error in the metrics, and `None` when the arguments are valid.
pub(crate) fn validation_error<R, T>(params: &T) -> Option<CallToolResult>
where
    R: OpengrokRepository + Send + Sync + 'static,
    T: Validate,
{
    match params.validate() {
        Ok(()) => None,
        Err(message) => {
            metrics().record_tool_error();
            Some(OpengrokServer::<R>::error_result(message))
        }
    }
}

/// Converts a service result into a tool result, recording failures as errors.
pub(crate) fn service_result<R>(result: Result<String, DomainError>) -> CallToolResult
where
    R: OpengrokRepository + Send + Sync + 'static,
{
    match result {
        Ok(text) => OpengrokServer::<R>::text_result(text),
        Err(error) => {
            metrics().record_tool_error();
            OpengrokServer::<R>::error_result(error.to_string())
        }
    }
}

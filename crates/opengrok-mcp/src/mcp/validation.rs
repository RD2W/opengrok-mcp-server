// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Maxim Krutovercev (RD2W) <mkrutovercev@yandex.ru>

//! Argument validation for MCP tool parameters.
//!
//! Handlers validate their parameters before building an OpenGrok request, so
//! invalid or unsafe arguments fail fast with a stable, user-facing message
//! instead of reaching the server. The helpers in this module are shared by
//! the per-parameter [`Validate`] implementations.

use crate::mcp::tools::{
    AdvancedSearchParams, GetAnnotationParams, GetFileContentParams, GetFileDefinitionsParams,
    GetFileGenreParams, GetGroupProjectsParams, GetHistoryParams, GetProjectPropertyParams,
    GetRepoPropertyParams, ListDirectoryParams, ListProjectFilesParams, ListProjectReposParams,
    SearchCodeParams, SearchDefinitionParams, SearchFilePathParams, SearchHistoryParams,
    SearchReferencesParams, SuggestParams,
};

/// Upper bound for the `max_results` argument.
const MAX_RESULTS_LIMIT: u32 = 1000;

/// Upper bound for the `max_hits_per_file` argument.
const MAX_HITS_PER_FILE_LIMIT: u32 = 1000;

/// Values accepted by the `sort` argument.
const SORT_VALUES: [&str; 3] = ["relevancy", "fullpath", "lastmodtime"];

/// Values accepted by the `suggest` `field` argument.
const SUGGEST_FIELDS: [&str; 6] = ["full", "defs", "refs", "path", "hist", "type"];

/// Values accepted by the `field` argument of `get_repo_property`.
const REPO_PROPERTY_FIELDS: [&str; 7] = [
    "type",
    "branch",
    "working",
    "remote",
    "parent",
    "currentVersion",
    "historyEnabled",
];

/// Returns `true` when a project argument means "all projects".
pub(crate) fn is_blank_project(value: &str) -> bool {
    value.trim().is_empty()
}

/// Validates a tool argument struct before it is used to build a request.
pub(crate) trait Validate {
    /// Returns a user-facing error message when the arguments are invalid.
    fn validate(&self) -> Result<(), String>;
}

/// Builds the uniform `invalid argument` message.
fn invalid(field: &str, reason: &str) -> String {
    format!("invalid argument '{field}': {reason}")
}

/// Rejects empty or whitespace-only values.
pub(crate) fn require_non_empty(field: &str, value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err(invalid(field, "must not be empty"));
    }
    Ok(())
}

/// Rejects control characters, which are never meaningful in tool arguments.
pub(crate) fn reject_control(field: &str, value: &str) -> Result<(), String> {
    if value.chars().any(char::is_control) {
        return Err(invalid(field, "must not contain control characters"));
    }
    Ok(())
}

/// Returns `true` when the path contains a `.` segment.
fn has_current_segment(value: &str) -> bool {
    value.split('/').any(|segment| segment == ".")
}

/// Returns `true` when the path contains a `..` segment.
fn has_parent_segment(value: &str) -> bool {
    value.split('/').any(|segment| segment == "..")
}

/// Returns `true` when the path contains an empty segment.
///
/// A single trailing slash is allowed on a directory path, so the final empty
/// segment is ignored when the value ends with `/`. Any other empty segment —
/// including a second trailing slash — is reported.
fn has_empty_segment(value: &str) -> bool {
    let value = value.strip_suffix('/').unwrap_or(value);
    value.split('/').any(str::is_empty)
}

/// Validates an absolute path relative to the OpenGrok source root.
pub(crate) fn validate_source_root_path(field: &str, value: &str) -> Result<(), String> {
    require_non_empty(field, value)?;
    reject_control(field, value)?;
    if !value.starts_with('/') {
        return Err(invalid(field, "must start with '/'"));
    }
    if value == "/" {
        return Err(invalid(field, "must not be the source root"));
    }
    // Inspect the substring after the leading slash explicitly: trimming would
    // hide a second leading slash such as `//proj`.
    if has_empty_segment(&value[1..]) {
        return Err(invalid(field, "must not contain empty path segments"));
    }
    if has_current_segment(value) {
        return Err(invalid(field, "must not contain '.' segments"));
    }
    if has_parent_segment(value) {
        return Err(invalid(field, "must not contain '..' segments"));
    }
    Ok(())
}

/// Validates a path relative to a project root.
pub(crate) fn validate_project_relative_path(field: &str, value: &str) -> Result<(), String> {
    require_non_empty(field, value)?;
    reject_control(field, value)?;
    if has_current_segment(value) {
        return Err(invalid(field, "must not contain '.' segments"));
    }
    if has_parent_segment(value) {
        return Err(invalid(field, "must not contain '..' segments"));
    }
    Ok(())
}

/// Validates a value that is embedded as a single URL path segment.
///
/// Control characters cannot appear in a path segment and are rejected first.
pub(crate) fn validate_url_segment(field: &str, value: &str) -> Result<(), String> {
    require_non_empty(field, value)?;
    reject_control(field, value)?;
    if value.contains('/')
        || value.contains("..")
        || value.contains('\\')
        || value.contains('?')
        || value.contains('#')
        || value.contains('%')
    {
        return Err(invalid(
            field,
            "must not contain '/', '..', a backslash, '?', '#' or '%'",
        ));
    }
    Ok(())
}

/// Checks that Lucene grouping delimiters are balanced and not escaped.
///
/// A backslash escapes the next character, so escaped delimiters are ignored.
/// Outside a double-quoted phrase, `"`, `(`, `[` and `{` open a group and their
/// closing counterparts close it; the first misplaced or unclosed delimiter is
/// reported. Inside a quoted phrase only an unescaped `"` is significant, so
/// parentheses and brackets that appear in the phrase are literal. Control
/// characters are rejected before the scan.
pub(crate) fn validate_lucene(field: &str, value: &str) -> Result<(), String> {
    reject_control(field, value)?;

    let mut open = Vec::new();
    let mut escaped = false;
    let mut in_quote = false;

    for ch in value.chars() {
        if escaped {
            escaped = false;
            continue;
        }

        match ch {
            '\\' => escaped = true,
            '"' => in_quote = !in_quote,
            _ if in_quote => {}
            '(' | '[' | '{' => open.push(ch),
            ')' | ']' | '}' => {
                let opener = match ch {
                    ')' => '(',
                    ']' => '[',
                    _ => '{',
                };
                if open.last() == Some(&opener) {
                    open.pop();
                } else {
                    return Err(invalid(field, &format!("contains an unbalanced '{ch}'")));
                }
            }
            _ => {}
        }
    }

    if let Some(opener) = open.first() {
        return Err(invalid(
            field,
            &format!("contains an unbalanced '{opener}'"),
        ));
    }
    if in_quote {
        return Err(invalid(field, "contains an unbalanced '\"'"));
    }
    if escaped {
        return Err(invalid(field, "contains a trailing escape"));
    }
    Ok(())
}

/// Validates the `max_results` argument.
pub(crate) fn validate_max_results(field: &str, value: u32) -> Result<(), String> {
    if !(1..=MAX_RESULTS_LIMIT).contains(&value) {
        return Err(invalid(
            field,
            &format!("must be between 1 and {MAX_RESULTS_LIMIT}"),
        ));
    }
    Ok(())
}

/// Validates the `max_hits_per_file` argument, where zero means unlimited.
pub(crate) fn validate_max_hits_per_file(field: &str, value: u32) -> Result<(), String> {
    if value > MAX_HITS_PER_FILE_LIMIT {
        return Err(invalid(
            field,
            &format!("must be between 0 and {MAX_HITS_PER_FILE_LIMIT}"),
        ));
    }
    Ok(())
}

/// Validates the `start` pagination argument.
pub(crate) fn validate_start(field: &str, value: i64) -> Result<(), String> {
    if !(0..=i64::from(u32::MAX)).contains(&value) {
        return Err(invalid(
            field,
            &format!("must be between 0 and {}", u32::MAX),
        ));
    }
    Ok(())
}

/// Validates the `sort` argument.
pub(crate) fn validate_sort(value: &str) -> Result<(), String> {
    validate_whitelist("sort", value, &SORT_VALUES)
}

/// Validates that a value belongs to a fixed set of accepted strings.
fn validate_whitelist(field: &str, value: &str, values: &[&str]) -> Result<(), String> {
    if !values.contains(&value) {
        return Err(invalid(
            field,
            &format!("must be one of: {}", values.join(", ")),
        ));
    }
    Ok(())
}

// -- Per-parameter implementations -----------------------------------------

/// Validates the optional `project` argument shared by the search tools.
///
/// An empty or whitespace-only value means "all projects", so it is accepted
/// and skipped; the caller maps it to an empty project list.
fn validate_optional_project(project: Option<&str>) -> Result<(), String> {
    if let Some(project) = project
        && !is_blank_project(project)
    {
        validate_url_segment("project", project)?;
    }
    Ok(())
}

/// Validates the arguments shared by the single-field search tools.
fn validate_search(
    field: &str,
    value: &str,
    project: Option<&str>,
    max_results: u32,
) -> Result<(), String> {
    require_non_empty(field, value)?;
    validate_lucene(field, value)?;
    validate_optional_project(project)?;
    validate_max_results("max_results", max_results)
}

impl Validate for SearchCodeParams {
    fn validate(&self) -> Result<(), String> {
        validate_search(
            "query",
            &self.query,
            self.project.as_deref(),
            self.max_results,
        )
    }
}

impl Validate for SearchDefinitionParams {
    fn validate(&self) -> Result<(), String> {
        validate_search(
            "symbol",
            &self.symbol,
            self.project.as_deref(),
            self.max_results,
        )
    }
}

impl Validate for SearchReferencesParams {
    fn validate(&self) -> Result<(), String> {
        validate_search(
            "symbol",
            &self.symbol,
            self.project.as_deref(),
            self.max_results,
        )
    }
}

impl Validate for SearchFilePathParams {
    fn validate(&self) -> Result<(), String> {
        validate_search(
            "path",
            &self.path,
            self.project.as_deref(),
            self.max_results,
        )
    }
}

impl Validate for SearchHistoryParams {
    fn validate(&self) -> Result<(), String> {
        validate_search(
            "hist",
            &self.hist,
            self.project.as_deref(),
            self.max_results,
        )
    }
}

impl Validate for AdvancedSearchParams {
    fn validate(&self) -> Result<(), String> {
        let query_fields = [
            ("full", self.full.as_deref()),
            ("def", self.def.as_deref()),
            ("symbol", self.symbol.as_deref()),
            ("path", self.path.as_deref()),
            ("hist", self.hist.as_deref()),
        ];
        for (field, value) in query_fields {
            if let Some(value) = value {
                require_non_empty(field, value)?;
                validate_lucene(field, value)?;
            }
        }

        if let Some(file_type) = &self.file_type {
            require_non_empty("file_type", file_type)?;
            reject_control("file_type", file_type)?;
        }
        validate_optional_project(self.project.as_deref())?;
        validate_max_results("max_results", self.max_results)?;
        if let Some(start) = self.start {
            validate_start("start", start)?;
        }
        if let Some(max_hits_per_file) = self.max_hits_per_file {
            validate_max_hits_per_file("max_hits_per_file", max_hits_per_file)?;
        }
        if let Some(sort) = &self.sort {
            validate_sort(sort)?;
        }

        if query_fields.iter().all(|(_, value)| value.is_none()) {
            return Err(invalid(
                "search",
                "at least one of full, def, symbol, path, hist is required",
            ));
        }
        Ok(())
    }
}

impl Validate for SuggestParams {
    fn validate(&self) -> Result<(), String> {
        validate_url_segment("project", &self.project)?;
        validate_whitelist("field", &self.field, &SUGGEST_FIELDS)?;

        let inputs = [
            ("full", self.full.as_deref()),
            ("defs", self.defs.as_deref()),
            ("refs", self.refs.as_deref()),
            ("path", self.path.as_deref()),
            ("file_type", self.file_type.as_deref()),
        ];
        for (field, value) in inputs {
            if let Some(value) = value {
                reject_control(field, value)?;
            }
        }

        // `hist` has no matching input, so there is nothing to bound the caret
        // against. Otherwise the bound counts characters, not UTF-8 bytes.
        let caret_input = match self.field.as_str() {
            "full" => self.full.as_deref(),
            "defs" => self.defs.as_deref(),
            "refs" => self.refs.as_deref(),
            "path" => self.path.as_deref(),
            "type" => self.file_type.as_deref(),
            _ => None,
        };
        if let Some(input) = caret_input
            && self.caret as usize > input.chars().count()
        {
            return Err(invalid("caret", "must not exceed the input length"));
        }
        Ok(())
    }
}

// -- Content, history and metadata tools ------------------------------------

impl Validate for GetFileContentParams {
    fn validate(&self) -> Result<(), String> {
        validate_url_segment("project", &self.project)?;
        validate_project_relative_path("path", &self.path)
    }
}

impl Validate for GetFileDefinitionsParams {
    fn validate(&self) -> Result<(), String> {
        validate_source_root_path("path", &self.path)
    }
}

impl Validate for GetFileGenreParams {
    fn validate(&self) -> Result<(), String> {
        validate_source_root_path("path", &self.path)
    }
}

impl Validate for ListDirectoryParams {
    fn validate(&self) -> Result<(), String> {
        validate_source_root_path("path", &self.path)
    }
}

impl Validate for GetHistoryParams {
    fn validate(&self) -> Result<(), String> {
        validate_source_root_path("path", &self.path)?;
        if let Some(max) = self.max {
            validate_max_results("max", max)?;
        }
        // `start` is a `u32`, so its range is enforced by the type.
        Ok(())
    }
}

impl Validate for GetAnnotationParams {
    fn validate(&self) -> Result<(), String> {
        validate_source_root_path("path", &self.path)
    }
}

impl Validate for ListProjectFilesParams {
    fn validate(&self) -> Result<(), String> {
        validate_url_segment("project", &self.project)?;
        // The project root is a valid directory, so `/` is accepted here.
        validate_project_relative_path("path", &self.path)
    }
}

impl Validate for ListProjectReposParams {
    fn validate(&self) -> Result<(), String> {
        validate_url_segment("project", &self.project)
    }
}

impl Validate for GetGroupProjectsParams {
    fn validate(&self) -> Result<(), String> {
        validate_url_segment("group", &self.group)
    }
}

impl Validate for GetProjectPropertyParams {
    fn validate(&self) -> Result<(), String> {
        validate_url_segment("project", &self.project)?;
        validate_url_segment("name", &self.name)
    }
}

impl Validate for GetRepoPropertyParams {
    fn validate(&self) -> Result<(), String> {
        validate_whitelist("field", &self.field, &REPO_PROPERTY_FIELDS)?;
        validate_source_root_path("repository", &self.repository)
    }
}

#[cfg(test)]
mod tests;

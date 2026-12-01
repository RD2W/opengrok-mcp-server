// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Maxim Krutovercev (RD2W) <mkrutovercev@yandex.ru>

use super::*;

fn error(field: &str, reason: &str) -> String {
    format!("invalid argument '{field}': {reason}")
}

#[test]
fn empty_values_are_rejected() {
    assert_eq!(
        require_non_empty("query", "  \t"),
        Err(error("query", "must not be empty"))
    );
    assert!(require_non_empty("query", "search").is_ok());
}

#[test]
fn source_root_paths_are_checked() {
    assert!(validate_source_root_path("path", "/proj/src").is_ok());
    assert_eq!(
        validate_source_root_path("path", "proj/src"),
        Err(error("path", "must start with '/'"))
    );
    assert_eq!(
        validate_source_root_path("path", "/"),
        Err(error("path", "must not be the source root"))
    );
    assert_eq!(
        validate_source_root_path("path", "/proj/../etc"),
        Err(error("path", "must not contain '..' segments"))
    );
}

#[test]
fn source_root_paths_reject_control_characters() {
    assert_eq!(
        validate_source_root_path("path", "/proj/a\u{0}b"),
        Err(error("path", "must not contain control characters"))
    );
}

#[test]
fn escaped_delimiters_are_balanced() {
    assert!(validate_lucene("query", r#"foo \"bar\" \(baz\)"#).is_ok());
    assert_eq!(
        validate_lucene("query", "(foo"),
        Err(error("query", "contains an unbalanced '('"))
    );
    assert_eq!(
        validate_lucene("query", "foo)"),
        Err(error("query", "contains an unbalanced ')'"))
    );
}

#[test]
fn quoted_parentheses_are_literal() {
    assert!(validate_lucene("query", r#""foo (bar""#).is_ok());
    assert!(validate_lucene("query", r#""foo [bar]""#).is_ok());
}

#[test]
fn unterminated_quoted_phrases_are_rejected() {
    assert_eq!(
        validate_lucene("query", "\"foo"),
        Err(error("query", "contains an unbalanced '\"'"))
    );
}

#[test]
fn mismatched_brackets_are_rejected() {
    assert_eq!(
        validate_lucene("query", "(foo]"),
        Err(error("query", "contains an unbalanced ']'"))
    );
}

#[test]
fn numeric_bounds_and_sort_are_checked() {
    assert_eq!(
        validate_max_results("max_results", 0),
        Err(error("max_results", "must be between 1 and 1000"))
    );
    assert!(validate_max_results("max_results", 25).is_ok());
    assert_eq!(
        validate_max_hits_per_file("max_hits_per_file", 1001),
        Err(error("max_hits_per_file", "must be between 0 and 1000"))
    );
    assert_eq!(
        validate_start("start", -1),
        Err(error("start", "must be between 0 and 4294967295"))
    );
    assert_eq!(
        validate_sort("date"),
        Err(error(
            "sort",
            "must be one of: relevancy, fullpath, lastmodtime"
        ))
    );
    assert!(validate_sort("relevancy").is_ok());
}

#[test]
fn url_segments_reject_traversal() {
    assert_eq!(
        validate_url_segment("project", "A/B"),
        Err(error(
            "project",
            "must not contain '/', '..' or a backslash"
        ))
    );
    assert!(validate_url_segment("project", "sample-project").is_ok());
}

#[test]
fn relative_paths_are_checked() {
    assert!(validate_project_relative_path("path", "/src/a.rs").is_ok());
    assert_eq!(
        validate_project_relative_path("path", "../a"),
        Err(error("path", "must not contain '..' segments"))
    );
}

#[test]
fn relative_paths_reject_control_characters() {
    assert_eq!(
        validate_project_relative_path("path", "a\u{0}b"),
        Err(error("path", "must not contain control characters"))
    );
}

#[test]
fn control_characters_are_rejected() {
    assert_eq!(
        reject_control("query", "a\u{0}b"),
        Err(error("query", "must not contain control characters"))
    );
    assert!(reject_control("query", "search").is_ok());
}

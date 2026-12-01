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

#[test]
fn control_characters_are_rejected_in_lucene_and_url_segments() {
    assert_eq!(
        validate_lucene("query", "a\u{0}b"),
        Err(error("query", "must not contain control characters"))
    );
    assert_eq!(
        validate_url_segment("project", "a\u{0}b"),
        Err(error("project", "must not contain control characters"))
    );
}

fn advanced_search_with(
    full: Option<&str>,
    start: Option<i64>,
    sort: Option<&str>,
) -> AdvancedSearchParams {
    AdvancedSearchParams {
        full: full.map(str::to_string),
        def: None,
        symbol: None,
        path: None,
        hist: None,
        file_type: None,
        project: None,
        max_results: 25,
        start,
        max_hits_per_file: None,
        sort: sort.map(str::to_string),
    }
}

#[test]
fn search_code_rejects_empty_and_long_queries() {
    let params = SearchCodeParams {
        query: "  ".into(),
        project: None,
        max_results: 25,
    };
    assert_eq!(params.validate(), Err(error("query", "must not be empty")));

    let params = SearchCodeParams {
        query: "search".into(),
        project: None,
        max_results: 1001,
    };
    assert_eq!(
        params.validate(),
        Err(error("max_results", "must be between 1 and 1000"))
    );

    assert!(
        SearchCodeParams {
            query: "search".into(),
            project: None,
            max_results: 25,
        }
        .validate()
        .is_ok()
    );
}

#[test]
fn search_code_validates_project_and_lucene() {
    let params = SearchCodeParams {
        query: "(foo".into(),
        project: None,
        max_results: 25,
    };
    assert_eq!(
        params.validate(),
        Err(error("query", "contains an unbalanced '('"))
    );

    let params = SearchCodeParams {
        query: "search".into(),
        project: Some("A/B".into()),
        max_results: 25,
    };
    assert_eq!(
        params.validate(),
        Err(error(
            "project",
            "must not contain '/', '..' or a backslash"
        ))
    );
}

#[test]
fn advanced_search_rejects_negative_start_and_unknown_sort() {
    let params = advanced_search_with(Some("search"), Some(-1), None);
    assert_eq!(
        params.validate(),
        Err(error("start", "must be between 0 and 4294967295"))
    );

    let params = advanced_search_with(Some("search"), None, Some("date"));
    assert_eq!(
        params.validate(),
        Err(error(
            "sort",
            "must be one of: relevancy, fullpath, lastmodtime"
        ))
    );

    assert!(
        advanced_search_with(Some("search"), Some(0), Some("relevancy"))
            .validate()
            .is_ok()
    );
}

#[test]
fn advanced_search_requires_a_search_field() {
    let params = advanced_search_with(None, None, None);
    assert_eq!(
        params.validate(),
        Err(error(
            "search",
            "at least one of full, def, symbol, path, hist is required"
        ))
    );
}

#[test]
fn advanced_search_validates_present_query_fields() {
    let params = advanced_search_with(Some("  "), None, None);
    assert_eq!(params.validate(), Err(error("full", "must not be empty")));

    let params = advanced_search_with(Some("(foo"), None, None);
    assert_eq!(
        params.validate(),
        Err(error("full", "contains an unbalanced '('"))
    );

    let mut params = advanced_search_with(Some("search"), None, None);
    params.file_type = Some("java\u{0}".into());
    assert_eq!(
        params.validate(),
        Err(error("file_type", "must not contain control characters"))
    );
}

#[test]
fn suggest_checks_field_and_caret() {
    let params = SuggestParams {
        project: "sample-project".into(),
        field: "symbol".into(),
        caret: 0,
        full: None,
        defs: None,
        refs: None,
        path: None,
        file_type: None,
    };
    assert_eq!(
        params.validate(),
        Err(error(
            "field",
            "must be one of: full, defs, refs, path, hist, type"
        ))
    );

    let params = SuggestParams {
        project: "sample-project".into(),
        field: "full".into(),
        caret: 4,
        full: Some("abc".into()),
        defs: None,
        refs: None,
        path: None,
        file_type: None,
    };
    assert_eq!(
        params.validate(),
        Err(error("caret", "must not exceed the input length"))
    );

    // The caret bound counts characters, not UTF-8 bytes.
    let params = SuggestParams {
        project: "sample-project".into(),
        field: "full".into(),
        caret: 4,
        full: Some("файл".into()),
        defs: None,
        refs: None,
        path: None,
        file_type: None,
    };
    assert!(params.validate().is_ok());

    let params = SuggestParams {
        project: "sample-project".into(),
        field: "full".into(),
        caret: 0,
        full: Some("a\u{0}b".into()),
        defs: None,
        refs: None,
        path: None,
        file_type: None,
    };
    assert_eq!(
        params.validate(),
        Err(error("full", "must not contain control characters"))
    );

    // `hist` has no matching input, so the caret is not bounded.
    let params = SuggestParams {
        project: "sample-project".into(),
        field: "hist".into(),
        caret: 10,
        full: None,
        defs: None,
        refs: None,
        path: None,
        file_type: None,
    };
    assert!(params.validate().is_ok());
}

#[test]
fn suggest_validates_project() {
    let params = SuggestParams {
        project: "A/B".into(),
        field: "full".into(),
        caret: 0,
        full: None,
        defs: None,
        refs: None,
        path: None,
        file_type: None,
    };
    assert_eq!(
        params.validate(),
        Err(error(
            "project",
            "must not contain '/', '..' or a backslash"
        ))
    );
}

#[test]
fn search_structs_reject_empty_primary_fields() {
    let cases = [
        (
            "symbol",
            SearchDefinitionParams {
                symbol: "  ".into(),
                project: None,
                max_results: 25,
            }
            .validate(),
        ),
        (
            "symbol",
            SearchReferencesParams {
                symbol: String::new(),
                project: None,
                max_results: 25,
            }
            .validate(),
        ),
        (
            "path",
            SearchFilePathParams {
                path: "\t".into(),
                project: None,
                max_results: 25,
            }
            .validate(),
        ),
        (
            "hist",
            SearchHistoryParams {
                hist: String::new(),
                project: None,
                max_results: 25,
            }
            .validate(),
        ),
    ];

    for (field, result) in cases {
        assert_eq!(result, Err(error(field, "must not be empty")), "{field}");
    }
}

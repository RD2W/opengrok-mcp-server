// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Maxim Krutovercev (RD2W) <mkrutovercev@yandex.ru>

use super::*;

#[test]
fn json_message_is_used() {
    assert_eq!(
        summarize_error_body(r#"{"message":"File points to outside of source root: /"}"#),
        "File points to outside of source root: /"
    );
}

#[test]
fn json_error_key_is_a_fallback() {
    assert_eq!(summarize_error_body(r#"{"error":"boom"}"#), "boom");
}

#[test]
fn html_404_uses_paragraph() {
    let body = "<html><head><title>OpenGrok</title></head><body><p class=\"enoent\">Cannot find file</p></body></html>";
    assert_eq!(summarize_error_body(body), "Cannot find file");
}

#[test]
fn html_400_uses_heading_and_message() {
    let body = "<html><head><title>Error report</title></head><body><h1>HTTP Status 400 – Bad Request</h1><p><b>Message</b> Invalid URI</p></body></html>";
    let summary = summarize_error_body(body);
    assert!(
        summary.contains("HTTP Status 400") && summary.contains("Invalid URI"),
        "{summary}"
    );
}

#[test]
fn entities_are_decoded() {
    assert_eq!(summarize_error_body("<p>A &amp; B &lt; C</p>"), "A & B < C");
}

#[test]
fn empty_body_has_a_reason() {
    assert_eq!(summarize_error_body("   \n"), "empty response body");
}

#[test]
fn plain_text_is_collapsed_and_bounded() {
    let summary = summarize_error_body(&format!("{}\n\nnext", "x".repeat(600)));
    assert!(summary.chars().count() <= 300 && summary.ends_with('…') && !summary.contains('\n'));
}

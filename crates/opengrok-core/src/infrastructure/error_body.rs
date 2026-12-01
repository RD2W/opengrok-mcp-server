// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Maxim Krutovercev (RD2W) <mkrutovercev@yandex.ru>

//! Short summaries for OpenGrok HTTP error bodies.
//!
//! OpenGrok answers with JSON, HTML error pages, or plain text depending on
//! the endpoint and the failure. The raw bodies are long and noisy, so this
//! module reduces them to a single-line summary that is suitable for logs and
//! tool output.

use std::collections::HashSet;

/// HTML tags whose text is worth keeping in an error page.
const HTML_TEXT_TAGS: [&str; 4] = ["title", "h1", "h2", "p"];

/// Boilerplate page text that carries no information on its own.
const HTML_BOILERPLATE: [&str; 2] = ["OpenGrok", "Error report"];

/// Maximum summary length, in characters.
const MAX_SUMMARY_CHARS: usize = 300;

/// Reason reported when nothing usable is left in the body.
const EMPTY_REASON: &str = "empty response body";

/// Reduces a raw OpenGrok error body to a short, single-line summary.
///
/// JSON objects yield their first non-empty `message` or `error` string,
/// HTML pages yield their `title`/`h1`/`h2`/`p` text, and anything else is
/// treated as plain text. Entities are decoded, whitespace is collapsed, and
/// the result is bounded to [`MAX_SUMMARY_CHARS`] characters.
// TODO(error-ux): remove this allowance once `HttpStatus` calls the summarizer.
#[allow(dead_code)]
pub(crate) fn summarize_error_body(body: &str) -> String {
    let trimmed = body.trim_start();
    let summary = if trimmed.starts_with('{') {
        summarize_json(trimmed).unwrap_or_else(|| collapse_whitespace(body))
    } else if trimmed.starts_with('<') {
        summarize_html(body)
    } else {
        collapse_whitespace(body)
    };

    if summary.is_empty() {
        EMPTY_REASON.to_string()
    } else {
        truncate(&summary)
    }
}

/// Extracts the first non-empty `message` or `error` string from a JSON body.
fn summarize_json(body: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(body).ok()?;
    let object = value.as_object()?;

    for key in ["message", "error"] {
        if let Some(text) = object.get(key).and_then(serde_json::Value::as_str) {
            let text = collapse_whitespace(&decode_entities(text));
            if !text.is_empty() {
                return Some(text);
            }
        }
    }
    None
}

/// Extracts the informative text from an HTML error page.
///
/// Texts are collected in document order, boilerplate is dropped when any
/// other candidate exists, duplicates are removed, and the remainder is
/// joined with an em dash.
fn summarize_html(body: &str) -> String {
    let lower = body.to_ascii_lowercase();
    let mut candidates: Vec<String> = Vec::new();
    let mut cursor = 0;

    while cursor < lower.len() {
        let Some(offset) = lower[cursor..].find('<') else {
            break;
        };
        let start = cursor + offset;
        let Some(end_offset) = lower[start..].find('>') else {
            break;
        };
        let tag_end = start + end_offset;
        cursor = tag_end + 1;

        let raw_tag = lower[start + 1..tag_end].trim();
        if raw_tag.starts_with('/') {
            continue;
        }
        let name = raw_tag.split_ascii_whitespace().next().unwrap_or_default();
        let Some(tag) = HTML_TEXT_TAGS.iter().copied().find(|tag| *tag == name) else {
            continue;
        };

        let close = format!("</{tag}");
        let Some(close_offset) = lower[cursor..].find(&close) else {
            continue;
        };
        let content_end = cursor + close_offset;
        let text = html_text(&body[cursor..content_end]);
        if !text.is_empty() {
            candidates.push(text);
        }
        cursor = content_end + close.len();
    }

    let has_signal = candidates
        .iter()
        .any(|candidate| !HTML_BOILERPLATE.contains(&candidate.as_str()));
    if has_signal {
        candidates.retain(|candidate| !HTML_BOILERPLATE.contains(&candidate.as_str()));
    }

    let mut seen = HashSet::new();
    candidates.retain(|candidate| seen.insert(candidate.clone()));

    let summary = candidates.join(" — ");
    if summary.is_empty() {
        // No structural tags: fall back to all visible text.
        html_text(body)
    } else {
        summary
    }
}

/// Decodes entities, strips tags, and collapses whitespace.
fn html_text(fragment: &str) -> String {
    collapse_whitespace(&decode_entities(&strip_tags(fragment)))
}

/// Removes markup by dropping everything between `<` and `>`.
fn strip_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;

    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        match rest[start..].find('>') {
            Some(end) => rest = &rest[start + end + 1..],
            None => rest = "",
        }
    }
    out.push_str(rest);
    out
}

/// Replaces the entities OpenGrok error pages commonly contain.
///
/// `&amp;` is decoded last so that doubly escaped input is not decoded twice.
fn decode_entities(text: &str) -> String {
    let mut out = text.to_string();
    for (entity, replacement) in [
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&nbsp;", " "),
        ("&amp;", "&"),
    ] {
        out = out.replace(entity, replacement);
    }
    out
}

/// Collapses every run of whitespace to a single space and trims the ends.
fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Bounds the summary to [`MAX_SUMMARY_CHARS`] characters.
fn truncate(summary: &str) -> String {
    if summary.chars().count() <= MAX_SUMMARY_CHARS {
        return summary.to_string();
    }
    let mut out: String = summary.chars().take(MAX_SUMMARY_CHARS - 1).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests;

// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Maxim Krutovercev (RD2W) <mkrutovercev@yandex.ru>

use crate::domain::*;

#[test]
fn directory_entry_dto_accepts_null_counts() {
    let dto: DirectoryEntryDto = serde_json::from_str(
        r#"{"path":"/src/main.rs","isDirectory":false,"numLines":null,"loc":null,"date":null,"description":null,"size":null}"#,
    )
    .unwrap();
    let entry: DirectoryEntry = dto.into();
    assert_eq!(entry.num_lines, 0);
    assert_eq!(entry.loc, 0);
}

#[test]
fn directory_entry_dto_accepts_missing_counts() {
    let dto: DirectoryEntryDto =
        serde_json::from_str(r#"{"path":"/src/main.rs","isDirectory":false}"#).unwrap();
    let entry: DirectoryEntry = dto.into();
    assert_eq!(entry.num_lines, 0);
    assert_eq!(entry.loc, 0);
}

#[test]
fn directory_entry_dto_keeps_present_counts() {
    let dto: DirectoryEntryDto = serde_json::from_str(
        r#"{"path":"/src/main.rs","isDirectory":false,"numLines":120,"loc":90}"#,
    )
    .unwrap();
    let entry: DirectoryEntry = dto.into();
    assert_eq!(entry.num_lines, 120);
    assert_eq!(entry.loc, 90);
}

#[test]
fn file_definition_dto_accepts_null_signature() {
    let dto: FileDefinitionDto = serde_json::from_str(
        r##"{"type":"macro","signature":null,"text":"#define X","symbol":"X","lineStart":8,"lineEnd":8,"line":8,"namespace":null}"##,
    )
    .unwrap();
    let definition: FileDefinition = dto.into();
    assert_eq!(definition.signature, "");
    assert_eq!(definition.symbol, "X");
}

#[test]
fn annotation_entry_dto_accepts_null_description() {
    let dto: AnnotationEntryDto = serde_json::from_str(
        r#"{"revision":"r1","author":"sample-author","description":null,"version":"0/1"}"#,
    )
    .unwrap();
    let entry: AnnotationEntry = dto.into();
    assert_eq!(entry.description, "");
    assert_eq!(entry.revision, "r1");
}

#[test]
fn history_entry_dto_accepts_null_tags() {
    let dto: HistoryEntryDto = serde_json::from_str(
        r#"{"revision":"r1","author":"sample-author","date":1,"message":"m","tags":null,"files":[]}"#,
    )
    .unwrap();
    let entry: HistoryEntry = dto.into();
    assert!(entry.tags.is_empty());
}

#[test]
fn history_entry_dto_accepts_string_tags() {
    let dto: HistoryEntryDto = serde_json::from_str(
        r#"{"revision":"r1","author":"sample-author","date":1,"message":"m","tags":"release","files":[]}"#,
    )
    .unwrap();
    let entry: HistoryEntry = dto.into();
    assert_eq!(entry.tags, vec!["release"]);
}

#[test]
fn history_entry_dto_accepts_missing_tags() {
    let dto: HistoryEntryDto = serde_json::from_str(
        r#"{"revision":"r1","author":"sample-author","date":1,"message":"m"}"#,
    )
    .unwrap();
    let entry: HistoryEntry = dto.into();
    assert!(entry.tags.is_empty());
}

#[test]
fn file_definition_dto_keeps_present_signature() {
    let dto: FileDefinitionDto = serde_json::from_str(
        r#"{"type":"function","signature":"int foo()","text":"int foo()","symbol":"foo","lineStart":1,"lineEnd":3,"line":1,"namespace":"ns"}"#,
    )
    .unwrap();
    let definition: FileDefinition = dto.into();
    assert_eq!(definition.signature, "int foo()");
}

#[test]
fn annotation_entry_dto_keeps_present_description() {
    let dto: AnnotationEntryDto = serde_json::from_str(
        r#"{"revision":"r1","author":"sample-author","description":"fix bug","version":"0/1"}"#,
    )
    .unwrap();
    let entry: AnnotationEntry = dto.into();
    assert_eq!(entry.description, "fix bug");
}

#[test]
fn history_entry_dto_accepts_array_tags() {
    let dto: HistoryEntryDto = serde_json::from_str(
        r#"{"revision":"r1","author":"sample-author","date":1,"message":"m","tags":["release","hotfix"],"files":[]}"#,
    )
    .unwrap();
    let entry: HistoryEntry = dto.into();
    assert_eq!(entry.tags, vec!["release", "hotfix"]);
}

#[test]
fn history_entry_dto_drops_empty_string_tags() {
    let dto: HistoryEntryDto = serde_json::from_str(
        r#"{"revision":"r1","author":"sample-author","date":1,"message":"m","tags":["release","","hotfix"],"files":[]}"#,
    )
    .unwrap();
    let entry: HistoryEntry = dto.into();
    assert_eq!(entry.tags, vec!["release", "hotfix"]);
}

#[test]
fn history_entry_dto_empty_string_tag_is_no_tag() {
    let dto: HistoryEntryDto = serde_json::from_str(
        r#"{"revision":"r1","author":"sample-author","date":1,"message":"m","tags":"","files":[]}"#,
    )
    .unwrap();
    let entry: HistoryEntry = dto.into();
    assert!(entry.tags.is_empty());
}

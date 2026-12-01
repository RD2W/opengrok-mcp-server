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

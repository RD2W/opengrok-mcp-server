// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Maxim Krutovercev (RD2W) <mkrutovercev@yandex.ru>

use super::*;

#[tokio::test]
async fn file_content_path_is_utf8_percent_encoded() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let (first, _headers) = read_request(&mut stream).await;

        assert!(
            first.contains("path=%2F%D0%BF"),
            "path must start with an encoded slash and UTF-8 bytes: {first}"
        );
        assert!(first.contains("%D0%BF"), "unexpected request: {first}");
        assert!(first.contains("%D1%84"), "unexpected request: {first}");
        assert!(
            !first.contains("%43F"),
            "path must be encoded as UTF-8 bytes, not code points: {first}"
        );

        let body = "text";
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(resp.as_bytes()).await.unwrap();
        stream.shutdown().await.unwrap();
    });

    let client = test_client(addr.port());
    let content = client.get_file_content("проект", "/файл.rs").await.unwrap();
    assert_eq!(content.text, "text");
}

#[tokio::test]
async fn reserved_characters_are_encoded() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let (first, _headers) = read_request(&mut stream).await;

        assert!(first.contains("%26"), "unescaped '&': {first}");
        assert!(first.contains("%3D"), "unescaped '=': {first}");
        assert!(first.contains("%23"), "unescaped '#': {first}");
        assert!(
            first.contains('+'),
            "space must be form-encoded as '+': {first}"
        );
        assert!(!first.contains("a&b=c#d e.rs"), "raw path leaked: {first}");

        let body = "text";
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(resp.as_bytes()).await.unwrap();
        stream.shutdown().await.unwrap();
    });

    let client = test_client(addr.port());
    let content = client
        .get_file_content("sample-project", "/a&b=c#d e.rs")
        .await
        .unwrap();
    assert_eq!(content.text, "text");
}

#[tokio::test]
async fn search_sends_repeated_project_keys() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let (first, _headers) = read_request(&mut stream).await;

        assert!(
            first.contains("projects=alpha"),
            "missing first project key: {first}"
        );
        assert!(
            first.contains("projects=beta"),
            "missing second project key: {first}"
        );

        let body = r#"{"time":0,"resultCount":0,"startDocument":0,"endDocument":0,"results":{}}"#;
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(resp.as_bytes()).await.unwrap();
        stream.shutdown().await.unwrap();
    });

    let client = test_client(addr.port());
    let req = SearchRequest {
        full: Some("x".into()),
        projects: vec!["alpha".into(), "beta".into()],
        ..Default::default()
    };
    let _ = client.search(&req).await.unwrap();
}

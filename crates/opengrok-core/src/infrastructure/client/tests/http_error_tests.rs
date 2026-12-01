// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Maxim Krutovercev (RD2W) <mkrutovercev@yandex.ru>

use super::*;

#[tokio::test]
async fn http_error_hides_html_body() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let (_first, _headers) = read_request(&mut stream).await;
        let body = r#"<!DOCTYPE html><html><head><title>OpenGrok</title></head><body><p class="enoent">Cannot find file</p></body></html>"#;
        let resp = format!(
            "HTTP/1.1 404 Not Found\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(resp.as_bytes()).await.unwrap();
        stream.shutdown().await.unwrap();
    });

    let client = test_client(addr.port());
    let err = client
        .list_directory("/proj")
        .await
        .unwrap_err()
        .to_string();
    assert!(err.contains("HTTP 404"), "unexpected error: {err}");
    assert!(err.contains("Cannot find file"), "unexpected error: {err}");
    assert!(!err.contains("<p"), "unexpected error: {err}");
    assert!(!err.contains("<html"), "unexpected error: {err}");
    assert!(!err.contains("<!DOCTYPE"), "unexpected error: {err}");
}

#[tokio::test]
async fn http_error_keeps_json_message() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let (_first, _headers) = read_request(&mut stream).await;
        let body = r#"{"message":"Unsupported operation"}"#;
        let resp = format!(
            "HTTP/1.1 500 Internal Server Error\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(resp.as_bytes()).await.unwrap();
        stream.shutdown().await.unwrap();
    });

    let client = test_client(addr.port());
    let err = client
        .list_directory("/proj")
        .await
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("Unsupported operation"),
        "unexpected error: {err}"
    );
    assert!(!err.contains('{'), "unexpected error: {err}");
}

#[tokio::test]
async fn http_error_plain_body_is_bounded() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let (_first, _headers) = read_request(&mut stream).await;
        let body = "x".repeat(1000);
        let resp = format!(
            "HTTP/1.1 500 Internal Server Error\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(resp.as_bytes()).await.unwrap();
        stream.shutdown().await.unwrap();
    });

    let client = test_client(addr.port());
    let err = client
        .list_directory("/proj")
        .await
        .unwrap_err()
        .to_string();
    assert!(err.chars().count() < 400, "error too long: {err}");
    assert!(err.ends_with('…'), "unexpected error: {err}");
}

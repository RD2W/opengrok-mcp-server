// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Maxim Krutovercev (RD2W) <mkrutovercev@yandex.ru>

use super::*;

#[tokio::test]
async fn list_directory_skips_leading_and_trailing_null_entries() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let (_first, _headers) = read_request(&mut stream).await;
        let body =
            r#"[null,{"path":"/src/main.rs","isDirectory":false,"numLines":null,"loc":null},null]"#;
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(resp.as_bytes()).await.unwrap();
        stream.shutdown().await.unwrap();
    });

    let client = test_client(addr.port());
    let entries = client.list_directory("/src").await.unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].path, "/src/main.rs");
}

#[tokio::test]
async fn list_directory_skips_middle_null_entry() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let (_first, _headers) = read_request(&mut stream).await;
        let body = r#"[{"path":"/src/a.rs","isDirectory":false,"numLines":null,"loc":null},null,{"path":"/src/b.rs","isDirectory":false,"numLines":null,"loc":null}]"#;
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(resp.as_bytes()).await.unwrap();
        stream.shutdown().await.unwrap();
    });

    let client = test_client(addr.port());
    let entries = client.list_directory("/src").await.unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].path, "/src/a.rs");
    assert_eq!(entries[1].path, "/src/b.rs");
}

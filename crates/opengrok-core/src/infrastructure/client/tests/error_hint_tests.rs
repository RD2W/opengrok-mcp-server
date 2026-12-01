// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Maxim Krutovercev (RD2W) <mkrutovercev@yandex.ru>

//! Path hints appended to 404/400 errors.

use super::*;

/// Reason phrase for the statuses these tests use.
fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        _ => "Error",
    }
}

/// Writes one minimal HTTP response with the given status and body.
async fn respond(stream: &mut TcpStream, status: u16, body: &str) {
    let resp = format!(
        "HTTP/1.1 {status} {}\r\nContent-Length: {}\r\n\r\n{body}",
        reason(status),
        body.len()
    );
    stream.write_all(resp.as_bytes()).await.unwrap();
    stream.shutdown().await.unwrap();
}

/// Serves exactly one request with the given status and body, returning the port.
async fn serve_once(status: u16, body: &'static str) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let (_first, _headers) = read_request(&mut stream).await;
        respond(&mut stream, status, body).await;
    });

    addr.port()
}

/// Serves two sequential requests with the given `(status, body)` pairs.
async fn serve_pair(first: (u16, &'static str), second: (u16, &'static str)) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        for (status, body) in [first, second] {
            let (mut stream, _) = listener.accept().await.unwrap();
            let (_first, _headers) = read_request(&mut stream).await;
            respond(&mut stream, status, body).await;
        }
    });

    addr.port()
}

#[tokio::test]
async fn unknown_prefix_lists_projects() {
    let port = serve_pair(
        (404, "Cannot find file"),
        (200, r#"["sample-project","other-project"]"#),
    )
    .await;

    let client = test_client(port);
    let err = client
        .list_directory("/alps/vendor")
        .await
        .unwrap_err()
        .to_string();

    assert!(err.contains("Cannot find file"), "unexpected error: {err}");
    assert!(
        err.contains("must start with an indexed project"),
        "unexpected error: {err}"
    );
    assert!(err.contains("/sample-project"), "unexpected error: {err}");
    assert!(err.contains("/other-project"), "unexpected error: {err}");
    assert!(!err.contains("<html"), "unexpected error: {err}");
}

#[tokio::test]
async fn project_case_is_corrected() {
    let port = serve_pair((404, "Cannot find file"), (200, r#"["SampleProject"]"#)).await;

    let client = test_client(port);
    let err = client
        .list_directory("/sampleproject/alps")
        .await
        .unwrap_err()
        .to_string();

    assert!(
        err.contains("should be '/SampleProject'"),
        "unexpected error: {err}"
    );
}

#[tokio::test]
async fn lookup_failure_falls_back_to_static_hint() {
    let port = serve_pair((404, "Cannot find file"), (404, "Not Found")).await;

    let client = test_client(port);
    let err = client
        .list_directory("/sample-project/missing")
        .await
        .unwrap_err()
        .to_string();

    assert!(err.contains("Cannot find file"), "unexpected error: {err}");
    assert!(
        err.contains("source-root-relative"),
        "unexpected error: {err}"
    );
}

#[tokio::test]
async fn root_path_gets_a_specific_hint() {
    let port = serve_once(404, "Cannot find file").await;

    let client = test_client(port);
    let err = client.list_directory("/").await.unwrap_err().to_string();

    assert!(
        err.contains("not the source root"),
        "unexpected error: {err}"
    );
}

#[tokio::test]
async fn outside_source_root_400_gets_the_static_hint() {
    let port = serve_once(
        400,
        r#"{"message":"File points to outside of source root: /"}"#,
    )
    .await;

    let client = test_client(port);
    let err = client
        .list_directory("/sample-project/missing")
        .await
        .unwrap_err()
        .to_string();

    assert!(
        err.contains("outside of source root"),
        "unexpected error: {err}"
    );
    assert!(
        err.contains("source-root-relative"),
        "unexpected error: {err}"
    );
}

#[tokio::test]
async fn outside_source_root_400_hint_requires_a_path() {
    let client = test_client(0);

    assert_eq!(
        client
            .error_hint(400, "File points to outside of source root: /", None)
            .await,
        None,
        "a 400 without a path context must not get the static path hint"
    );
    assert_eq!(
        client
            .error_hint(
                400,
                "File points to outside of source root: /",
                Some("/proj")
            )
            .await,
        Some(STATIC_PATH_HINT.to_string()),
        "a 400 with a path context must get the static path hint"
    );
}

#[tokio::test]
async fn exact_project_segment_is_explained() {
    let port = serve_pair((404, "Cannot find file"), (200, r#"["sample-project"]"#)).await;

    let client = test_client(port);
    let err = client
        .list_directory("/sample-project/missing")
        .await
        .unwrap_err()
        .to_string();

    assert!(
        err.contains("check the path after '/sample-project'"),
        "unexpected error: {err}"
    );
}

#[tokio::test]
async fn project_list_is_truncated_with_a_remainder() {
    let port = serve_pair(
        (404, "Cannot find file"),
        (
            200,
            r#"["sample-project","other-project","third-project","fourth-project","fifth-project","sixth-project","seventh-project","eighth-project","ninth-project","tenth-project","eleventh-project"]"#,
        ),
    )
    .await;

    let client = test_client(port);
    let err = client
        .list_directory("/unknown-prefix/file")
        .await
        .unwrap_err()
        .to_string();

    assert!(
        err.contains("must start with an indexed project"),
        "unexpected error: {err}"
    );
    assert!(err.contains("(and 1 more)"), "unexpected error: {err}");
    assert!(
        !err.contains("/eleventh-project"),
        "only the first ten projects may be listed: {err}"
    );
}

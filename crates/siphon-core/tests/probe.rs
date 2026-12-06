mod support;

use siphon_core::http::probe::probe;
use siphon_core::protocol::Protocol;
use support::{TestServer, FILE};

#[tokio::test]
async fn probes_size_ranges_and_final_url() {
    let server = TestServer::spawn().await;
    let probe = probe(&reqwest::Client::new(), &server.url("/file.bin"))
        .await
        .unwrap();
    assert_eq!(probe.total_bytes, Some(FILE.len() as u64));
    assert!(probe.supports_ranges);
    assert_eq!(probe.final_url, server.url("/file.bin"));
}

#[tokio::test]
async fn falls_back_to_range_get_when_head_is_unsupported() {
    let server = TestServer::spawn().await;
    let probe = probe(&reqwest::Client::new(), &server.url("/no-head"))
        .await
        .unwrap();
    assert_eq!(probe.total_bytes, Some(FILE.len() as u64));
}

#[tokio::test]
async fn follows_redirects() {
    let server = TestServer::spawn().await;
    let probe = probe(&reqwest::Client::new(), &server.url("/redirect"))
        .await
        .unwrap();
    assert_eq!(probe.final_url, server.url("/file.bin"));
}

#[tokio::test]
async fn reads_disposition_filename() {
    let server = TestServer::spawn().await;
    let probe = probe(&reqwest::Client::new(), &server.url("/disposition"))
        .await
        .unwrap();
    assert_eq!(probe.filename.as_deref(), Some("Relatório final.pdf"));
}

#[tokio::test]
async fn detects_range_support_when_head_omits_accept_ranges() {
    let server = TestServer::spawn().await;
    let probe = probe(&reqwest::Client::new(), &server.url("/head-no-accept"))
        .await
        .unwrap();
    assert_eq!(probe.total_bytes, Some(FILE.len() as u64));
    assert!(probe.supports_ranges);
}

#[tokio::test]
async fn names_the_file_after_the_url_without_content_disposition() {
    let server = TestServer::spawn().await;
    let probe = probe(&reqwest::Client::new(), &server.url("/file.bin"))
        .await
        .unwrap();
    assert_eq!(probe.filename.as_deref(), Some("file.bin"));
}

#[tokio::test]
async fn reports_the_content_type_and_http_protocol() {
    let server = TestServer::spawn().await;
    let probe = probe(&reqwest::Client::new(), &server.url("/page"))
        .await
        .unwrap();
    assert_eq!(probe.protocol, Protocol::Http);
    assert_eq!(
        probe.content_type.as_deref(),
        Some("text/html; charset=utf-8")
    );
}

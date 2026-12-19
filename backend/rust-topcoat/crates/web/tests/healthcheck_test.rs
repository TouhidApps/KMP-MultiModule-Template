//! `server healthcheck`: Docker's HEALTHCHECK for an image with no shell or
//! curl (docs/guides/deploy.md).

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::time::{Duration, Instant};

use app_web::healthcheck::probe;

/// Answers one request with `response`, or never answers when it is `None`.
fn one_shot_server(response: Option<&'static str>) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0u8; 1024];
        let read = stream.read(&mut request).unwrap();
        let request = String::from_utf8_lossy(&request[..read]).into_owned();
        assert!(request.starts_with("GET /health HTTP/1.1\r\n"), "{request}");
        match response {
            Some(response) => stream.write_all(response.as_bytes()).unwrap(),
            None => std::thread::sleep(Duration::from_secs(5)),
        }
    });
    addr
}

const TIMEOUT: Duration = Duration::from_secs(1);

#[test]
fn healthy_when_health_answers_200() {
    let addr = one_shot_server(Some(
        "HTTP/1.1 200 OK\r\ncontent-length: 11\r\n\r\n{\"ok\":true}",
    ));
    assert_eq!(probe(addr, TIMEOUT), Ok(()));
}

#[test]
fn unhealthy_when_health_answers_503() {
    let addr = one_shot_server(Some(
        "HTTP/1.1 503 Service Unavailable\r\ncontent-length: 12\r\n\r\n{\"ok\":false}",
    ));
    assert_eq!(probe(addr, TIMEOUT), Err("/health answered 503".to_owned()));
}

#[test]
fn unhealthy_when_nothing_listens() {
    let addr = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let error = probe(addr, TIMEOUT).unwrap_err();
    assert!(error.starts_with("cannot connect"), "{error}");
}

#[test]
fn unhealthy_when_the_server_hangs() {
    let addr = one_shot_server(None);
    let started = Instant::now();
    let error = probe(addr, TIMEOUT).unwrap_err();
    assert!(error.starts_with("no answer"), "{error}");
    assert!(started.elapsed() < Duration::from_secs(3));
}

#[test]
fn asks_the_port_from_port_on_loopback() {
    use app_web::healthcheck::local_addr;
    assert_eq!(local_addr(Some("8080")).to_string(), "127.0.0.1:8080");
    assert_eq!(local_addr(None).to_string(), "127.0.0.1:3000");
    assert_eq!(local_addr(Some("not a port")).to_string(), "127.0.0.1:3000");
}

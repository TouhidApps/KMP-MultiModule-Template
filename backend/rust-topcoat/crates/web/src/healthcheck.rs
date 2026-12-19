//! `server healthcheck`: asks this server's `/health` and exits 0 when it
//! answers 200. The image has no shell or curl, so Docker's `HEALTHCHECK` and
//! Compose's `healthcheck` run the server binary itself (docs/guides/deploy.md).

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

/// How long the whole check may take before the server counts as unhealthy.
pub const TIMEOUT: Duration = Duration::from_secs(3);

/// `GET /health` on `addr`: `Ok` for `200`, otherwise why not.
///
/// # Errors
/// When nothing listens, nothing answers within `timeout`, or the answer is
/// not `200`.
pub fn probe(addr: SocketAddr, timeout: Duration) -> Result<(), String> {
    let mut stream = TcpStream::connect_timeout(&addr, timeout)
        .map_err(|error| format!("cannot connect to {addr}: {error}"))?;
    stream
        .set_read_timeout(Some(timeout))
        .and_then(|()| stream.set_write_timeout(Some(timeout)))
        .map_err(|error| format!("cannot set timeouts: {error}"))?;
    let request = format!("GET /health HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    stream
        .write_all(request.as_bytes())
        .map_err(|error| format!("cannot send: {error}"))?;

    let mut head = [0u8; 64];
    let read = stream
        .read(&mut head)
        .map_err(|error| format!("no answer within {}s: {error}", timeout.as_secs()))?;
    let status = std::str::from_utf8(&head[..read])
        .ok()
        .and_then(|text| text.split_whitespace().nth(1))
        .unwrap_or("nothing");
    if status == "200" {
        Ok(())
    } else {
        Err(format!("/health answered {status}"))
    }
}

/// The address the server listens on, from `PORT` (default 3000), always
/// asked on loopback.
#[must_use]
pub fn local_addr(port: Option<&str>) -> SocketAddr {
    let port = port.and_then(|port| port.parse().ok()).unwrap_or(3000);
    SocketAddr::from(([127, 0, 0, 1], port))
}

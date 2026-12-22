//! A small web server for one amplifier on a home network. Each request has its
//! own thread and strict limits, so a slow or broken client affects only itself.
use std::io::{Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::Arc;
use std::time::{Duration, Instant};

const MAX_CLIENTS: usize = 32;
const MAX_HEAD: usize = 16 * 1024;
const MAX_BODY: usize = 64 * 1024;
const PATIENCE: Duration = Duration::from_secs(5);

pub struct Request {
    pub post: bool,
    /// Without the query.
    pub path: String,
    pub body: Vec<u8>,
}
pub struct Response {
    pub status: u16,
    pub kind: &'static str,
    pub body: Vec<u8>,
}
impl Response {
    pub fn json(status: u16, v: &serde_json::Value) -> Self {
        Self {
            status,
            kind: "application/json",
            body: v.to_string().into_bytes(),
        }
    }
    pub fn error(status: u16, text: &str) -> Self {
        Self::json(status, &serde_json::json!({"error": text}))
    }
}

/// Accept only names that are really ours. Otherwise a page on the internet
/// could point its own name at this address and take control.
fn ours(host: &str, name: &str) -> bool {
    let bare = match host.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(""),
        None => host.rsplit_once(':').map_or(host, |(h, _)| h),
    };
    let bare = bare.to_lowercase();
    let name = name.to_lowercase();
    bare.parse::<IpAddr>().is_ok()
        || bare == "localhost"
        || (!name.is_empty() && (bare == name || bare == name + ".local"))
}

fn read_request(s: &mut TcpStream, name: &str) -> Result<Request, Response> {
    let bad = |t: &str| Response::error(400, t);
    let until = Instant::now() + PATIENCE;
    let mut data = Vec::new();
    let mut more = |data: &mut Vec<u8>| -> Result<(), Response> {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() || s.set_read_timeout(Some(left)).is_err() {
            return Err(Response::error(408, "too slow"));
        }
        let mut chunk = [0; 4096];
        match s.read(&mut chunk) {
            Ok(n) if n > 0 => data.extend_from_slice(&chunk[..n]),
            _ => return Err(Response::error(408, "incomplete")),
        }
        Ok(())
    };
    let end = loop {
        if let Some(i) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        if data.len() > MAX_HEAD {
            return Err(Response::error(431, "headers too long"));
        }
        more(&mut data)?;
    };
    let head = std::str::from_utf8(&data[..end])
        .map_err(|_| bad("bad headers"))?
        .to_string();
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or("").split(' ');
    let (method, target) = (first.next().unwrap_or(""), first.next().unwrap_or(""));
    let post = match method {
        "GET" => false,
        "POST" => true,
        _ => return Err(Response::error(405, "method not allowed")),
    };
    let (mut host, mut length, mut key) = (None, 0usize, false);
    for l in lines {
        let (k, v) = l.split_once(':').ok_or_else(|| bad("bad header"))?;
        match k.to_ascii_lowercase().as_str() {
            "host" => host = Some(v.trim()),
            "content-length" => length = v.trim().parse().map_err(|_| bad("bad length"))?,
            "transfer-encoding" => return Err(bad("not supported")),
            // Browsers do not let other sites send this without permission.
            "x-stg" => key = v.trim() == "1",
            _ => {}
        }
    }
    if !host.is_some_and(|h| ours(h, name)) || (post && !key) {
        return Err(Response::error(403, "forbidden"));
    }
    if length > MAX_BODY {
        return Err(Response::error(413, "too large"));
    }
    let path = target.split('?').next().unwrap_or("").to_string();
    let mut body = data.split_off(end + 4);
    while body.len() < length {
        more(&mut body)?;
    }
    body.truncate(length);
    Ok(Request { post, path, body })
}

fn answer(mut s: TcpStream, name: &str, handle: &dyn Fn(Request) -> Response) {
    let _ = s.set_write_timeout(Some(PATIENCE));
    let r = match read_request(&mut s, name) {
        Ok(q) => handle(q),
        Err(r) => r,
    };
    let head = format!(
        "HTTP/1.1 {} -\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\
         X-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\n\
         Content-Security-Policy: default-src 'self'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:\r\n\r\n",
        r.status, r.kind, r.body.len()
    );
    let _ = s
        .write_all(head.as_bytes())
        .and_then(|_| s.write_all(&r.body));
    let _ = s.shutdown(std::net::Shutdown::Write);
}

/// Serve for ever. A panic in `handle` ends only its own request.
pub fn serve(
    listener: TcpListener,
    name: String,
    handle: impl Fn(Request) -> Response + Send + Sync + 'static,
) {
    let (shared, clients) = (Arc::new((name, handle)), Arc::new(AtomicUsize::new(0)));
    struct Seat(Arc<AtomicUsize>);
    impl Drop for Seat {
        fn drop(&mut self) {
            self.0.fetch_sub(1, SeqCst);
        }
    }
    loop {
        let Ok((stream, _)) = listener.accept() else {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        clients.fetch_add(1, SeqCst);
        let seat = Seat(clients.clone());
        if clients.load(SeqCst) > MAX_CLIENTS {
            continue;
        }
        let shared = shared.clone();
        let _ = std::thread::Builder::new()
            .name("web".into())
            .stack_size(512 * 1024)
            .spawn(move || {
                let _seat = seat;
                answer(stream, &shared.0, &shared.1);
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn start() -> std::net::SocketAddr {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let a = l.local_addr().unwrap();
        std::thread::spawn(|| {
            serve(l, "Pedal".into(), |q| {
                assert!(q.path != "/panic");
                Response::json(200, &serde_json::json!({"path": q.path, "n": q.body.len()}))
            })
        });
        a
    }
    fn ask(a: std::net::SocketAddr, text: &str) -> String {
        let mut s = TcpStream::connect(a).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(8))).unwrap();
        s.write_all(text.as_bytes()).unwrap();
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        out
    }
    #[test]
    fn refuses_strangers_and_abuse_but_keeps_serving() {
        let a = start();
        let code = |t: &str| ask(a, t).split(' ').nth(1).unwrap_or("").to_string();
        for host in [
            "127.0.0.1",
            "192.168.1.5:80",
            "pedal",
            "PEDAL.local:80",
            "[::1]:80",
            "localhost",
        ] {
            assert_eq!(
                code(&format!("GET / HTTP/1.1\r\nHost: {host}\r\n\r\n")),
                "200",
                "{host}"
            );
        }
        for host in ["evil.com", "pedal.evil.com", "127.0.0.1.evil.com", ""] {
            assert_eq!(
                code(&format!("GET / HTTP/1.1\r\nHost: {host}\r\n\r\n")),
                "403",
                "{host}"
            );
        }
        assert_eq!(code("GET / HTTP/1.1\r\n\r\n"), "403");
        assert_eq!(code("POST /x HTTP/1.1\r\nHost: localhost\r\n\r\n"), "403");
        assert!(ask(a, "POST /x?compact=1 HTTP/1.1\r\nHost: localhost\r\nX-STG: 1\r\nContent-Length: 2\r\n\r\n{}").contains("\"n\":2"));
        assert_eq!(code("POST /x HTTP/1.1\r\nHost: localhost\r\nX-STG: 1\r\nContent-Length: 99999999\r\n\r\n"), "413");
        assert_eq!(code("BREW / HTTP/1.1\r\n\r\n"), "405");
        assert_eq!(code("\u{1}\u{2}\r\n\r\n"), "405");
        ask(a, "GET /panic HTTP/1.1\r\nHost: localhost\r\n\r\n");
        // Clients that never finish must not hold the others.
        let _slow: Vec<_> = (0..20)
            .map(|_| {
                let mut s = TcpStream::connect(a).unwrap();
                s.write_all(b"GET / HT").unwrap();
                s
            })
            .collect();
        let t = Instant::now();
        assert_eq!(code("GET / HTTP/1.1\r\nHost: localhost\r\n\r\n"), "200");
        assert!(t.elapsed() < Duration::from_millis(500));
    }
}

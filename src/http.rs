//! A small web server for one amplifier on a home network. Each request has its
//! own thread and strict limits, so a slow or broken client affects only itself.
use std::fs::File;
use std::io::{self, Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::Arc;
use std::time::{Duration, Instant};

const MAX_CLIENTS: usize = 32;
const MAX_HEAD: usize = 16 * 1024;
const PATIENCE: Duration = Duration::from_secs(5);
/// Slowest upload accepted, in bytes per second.
const SLOWEST: u64 = 50_000;

pub struct Request<'a> {
    pub post: bool,
    /// Without the query.
    pub path: String,
    query: String,
    /// The request comes from the amplifier itself: the Pisound button.
    pub local: bool,
    /// Permission to replace the memory with a backup.
    pub replace: bool,
    length: usize,
    body: Body<'a>,
}
struct Body<'a> {
    start: Vec<u8>,
    stream: &'a mut TcpStream,
}

fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        let hex = s
            .get(i + 1..i + 3)
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (b[i], hex) {
            (b'%', Some(v)) => {
                out.push(v);
                i += 2;
            }
            (b'+', _) => out.push(b' '),
            (c, _) => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

impl Request<'_> {
    pub fn query(&self, key: &str) -> String {
        let mut pairs = self.query.split('&').filter_map(|p| p.split_once('='));
        pairs
            .find(|(k, _)| *k == key)
            .map_or(String::new(), |(_, v)| unescape(v))
    }
    /// Pass the body on as it arrives.
    pub fn copy_body(&mut self, limit: usize, to: &mut dyn Write) -> Result<(), String> {
        if self.length > limit {
            return Err("The file is too large".into());
        }
        let time = PATIENCE + Duration::from_secs(self.length as u64 / SLOWEST);
        let until = Instant::now() + time;
        let mut left = self.length;
        let first = &self.body.start[..self.body.start.len().min(left)];
        to.write_all(first).map_err(|e| e.to_string())?;
        left -= first.len();
        let mut chunk = vec![0; 64 * 1024];
        while left > 0 {
            let time = until.saturating_duration_since(Instant::now());
            let stream = &mut *self.body.stream;
            if time.is_zero() || stream.set_read_timeout(Some(time)).is_err() {
                return Err("The upload is too slow".into());
            }
            let n = chunk.len().min(left);
            match stream.read(&mut chunk[..n]) {
                Ok(n) if n > 0 => {
                    to.write_all(&chunk[..n]).map_err(|e| e.to_string())?;
                    left -= n;
                }
                _ => return Err("The upload was cut".into()),
            }
        }
        self.length = 0;
        Ok(())
    }
    pub fn body(&mut self, limit: usize) -> Result<Vec<u8>, String> {
        let mut v = vec![];
        self.copy_body(limit, &mut v)?;
        Ok(v)
    }
    /// An empty body is an empty object.
    pub fn json(&mut self) -> Result<serde_json::Value, String> {
        let b = self.body(64 * 1024)?;
        if b.is_empty() {
            return Ok(serde_json::json!({}));
        }
        serde_json::from_slice(&b).map_err(|_| "Bad request".into())
    }
}

pub enum Content {
    Bytes(Vec<u8>),
    Static(&'static [u8]),
    File(File),
}
pub struct Response {
    pub status: u16,
    pub kind: &'static str,
    pub content: Content,
    /// The browser saves it with this name instead of showing it.
    pub download: Option<&'static str>,
}
impl Response {
    pub fn new(kind: &'static str, content: Content) -> Self {
        Self {
            status: 200,
            kind,
            content,
            download: None,
        }
    }
    pub fn json(status: u16, v: &serde_json::Value) -> Self {
        Self {
            status,
            ..Self::new("application/json", Content::Bytes(v.to_string().into()))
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

fn read_request<'a>(s: &'a mut TcpStream, name: &str) -> Result<Request<'a>, Response> {
    let bad = |t: &str| Response::error(400, t);
    let until = Instant::now() + PATIENCE;
    let mut data = Vec::new();
    let end = loop {
        if let Some(i) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        if data.len() > MAX_HEAD {
            return Err(Response::error(431, "headers too long"));
        }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() || s.set_read_timeout(Some(left)).is_err() {
            return Err(Response::error(408, "too slow"));
        }
        let mut chunk = [0; 4096];
        match s.read(&mut chunk) {
            Ok(n) if n > 0 => data.extend_from_slice(&chunk[..n]),
            _ => return Err(Response::error(408, "incomplete")),
        }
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
    let (mut host, mut length, mut key, mut replace) = (None, 0usize, false, false);
    for l in lines {
        let (k, v) = l.split_once(':').ok_or_else(|| bad("bad header"))?;
        match k.to_ascii_lowercase().as_str() {
            "host" => host = Some(v.trim()),
            "content-length" => length = v.trim().parse().map_err(|_| bad("bad length"))?,
            "transfer-encoding" => return Err(bad("not supported")),
            "expect" => return Err(Response::error(417, "not supported")),
            // Browsers do not let other sites send this without permission.
            "x-stg" => key = v.trim() == "1",
            "x-stg-restore" => replace = v.trim() == "replace",
            _ => {}
        }
    }
    if !host.is_some_and(|h| ours(h, name)) || (post && !key) {
        return Err(Response::error(403, "forbidden"));
    }
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let local = s.peer_addr().is_ok_and(|a| a.ip().is_loopback());
    Ok(Request {
        post,
        path: path.into(),
        query: query.into(),
        local,
        replace,
        length,
        body: Body {
            start: data.split_off(end + 4),
            stream: s,
        },
    })
}

fn reply(s: &mut TcpStream, r: Response) -> io::Result<()> {
    let length = match &r.content {
        Content::Bytes(b) => b.len() as u64,
        Content::Static(b) => b.len() as u64,
        Content::File(f) => f.metadata()?.len(),
    };
    let save = r.download.map_or(String::new(), |n| {
        format!("Content-Disposition: attachment; filename=\"{n}\"\r\n")
    });
    let head = format!(
        "HTTP/1.1 {} -\r\nContent-Type: {}\r\nContent-Length: {length}\r\n{save}Connection: close\r\n\
         Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\n\
         Content-Security-Policy: default-src 'self'; script-src 'unsafe-inline'; \
         style-src 'unsafe-inline'; img-src 'self' data: blob:\r\n\r\n",
        r.status, r.kind
    );
    s.set_write_timeout(Some(PATIENCE))?;
    s.write_all(head.as_bytes())?;
    match r.content {
        Content::Bytes(b) => s.write_all(&b)?,
        Content::Static(b) => s.write_all(b)?,
        Content::File(mut f) => {
            io::copy(&mut f, s)?;
        }
    }
    s.shutdown(std::net::Shutdown::Write)?;
    // Read what was left unread, or the client may lose the answer.
    s.set_read_timeout(Some(Duration::from_millis(500)))?;
    let mut sink = [0; 4096];
    for _ in 0..256 {
        if s.read(&mut sink)? == 0 {
            break;
        }
    }
    Ok(())
}

/// Serve for ever. A panic in `handle` ends only its own request.
pub fn serve(
    listener: TcpListener,
    name: String,
    handle: impl Fn(&mut Request) -> Response + Send + Sync + 'static,
) {
    let (shared, clients) = (Arc::new((name, handle)), Arc::new(AtomicUsize::new(0)));
    struct Seat(Arc<AtomicUsize>);
    impl Drop for Seat {
        fn drop(&mut self) {
            self.0.fetch_sub(1, SeqCst);
        }
    }
    loop {
        let Ok((mut stream, _)) = listener.accept() else {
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
            .spawn(move || {
                let _seat = seat;
                crate::rt::give_way();
                let answer = match read_request(&mut stream, &shared.0) {
                    Ok(mut q) => shared.1(&mut q),
                    Err(r) => r,
                };
                let _ = reply(&mut stream, answer);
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
                match q.body(1000) {
                    Ok(b) => Response::json(
                        200,
                        &serde_json::json!({"n": b.len(), "name": q.query("name")}),
                    ),
                    Err(e) => Response::error(413, &e),
                }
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
        let get = |host: &str| code(&format!("GET / HTTP/1.1\r\nHost: {host}\r\n\r\n"));
        for host in [
            "127.0.0.1",
            "192.168.1.5:80",
            "pedal",
            "PEDAL.local:80",
            "[::1]:80",
            "localhost",
        ] {
            assert_eq!(get(host), "200", "{host}");
        }
        for host in ["evil.com", "pedal.evil.com", "127.0.0.1.evil.com", ""] {
            assert_eq!(get(host), "403", "{host}");
        }
        assert_eq!(code("GET / HTTP/1.1\r\n\r\n"), "403");
        assert_eq!(code("POST /x HTTP/1.1\r\nHost: localhost\r\n\r\n"), "403");
        let post =
            "POST /x?a=1&name=a%20b%2Fc+d%C3%B1%zz HTTP/1.1\r\nHost: localhost\r\nX-STG: 1\r\n";
        let full = ask(a, &format!("{post}Content-Length: 2\r\n\r\n{{}}"));
        assert!(
            full.contains("\"n\":2") && full.contains("a b/c dñ%zz"),
            "{full}"
        );
        assert_eq!(
            code(&format!("{post}Content-Length: 99999999\r\n\r\n")),
            "413"
        );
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
        assert_eq!(get("localhost"), "200");
        assert!(t.elapsed() < Duration::from_millis(900));
    }
}

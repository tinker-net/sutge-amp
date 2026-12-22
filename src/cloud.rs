//! Optional access to TONE3000: sign-in with a code, lists and downloads. `curl`
//! speaks to the network; the audio knows nothing about any of this.
use serde_json::{json, Value};
use std::io::Write;
use std::net::{IpAddr, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const BASE: &str = "https://www.tone3000.com/api/v1/";
const OWN: [&str; 3] = ["www.tone3000.com", "tone3000.com", "files.tone3000.com"];
const LIMIT: usize = 32 << 20;

struct Pending {
    code: String,
    until: Instant,
    interval: u64,
    next: Instant,
}
pub struct Cloud {
    file: PathBuf,
    client: String,
    access: String,
    refresh: String,
    /// Seconds since 1970.
    expires: u64,
    pending: Option<Pending>,
}
/// A downloaded capture and the name that it should have in the library.
pub struct Download {
    pub name: String,
    pub data: Vec<u8>,
}

fn now() -> u64 {
    let t = SystemTime::now().duration_since(UNIX_EPOCH);
    t.map_or(0, |d| d.as_secs())
}
fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}
fn escape(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            b => format!("%{b:02X}"),
        })
        .collect()
}
fn host(url: &str) -> Option<&str> {
    let rest = url.strip_prefix("https://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    (!host.is_empty() && !host.contains(['@', ':', '[', '"', '\\'])).then_some(host)
}
fn public(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => {
            let o = a.octets();
            !(a.is_private()
                || a.is_loopback()
                || a.is_link_local()
                || a.is_multicast()
                || a.is_broadcast()
                || o[0] == 0
                || o[0] >= 240
                || (o[0] == 100 && (64..128).contains(&o[1])))
        }
        IpAddr::V6(a) => a.segments()[0] & 0xE000 == 0x2000,
    }
}

struct Reply {
    status: u16,
    redirect: String,
    body: Vec<u8>,
}
/// Secrets go through standard input, never in the command line, where any
/// program could read them.
fn curl(url: &str, form: Option<&str>, token: Option<&str>) -> Result<Reply, String> {
    let offline = || "TONE3000 network unavailable".to_string();
    let host = host(url).ok_or("Unsafe TONE3000 address")?;
    let mut config = format!(
        "url = \"{}\"\nresolve = \"",
        url.replace(['"', '\\', '\n', '\r'], "")
    );
    // Go to the address that was checked, whatever the name says later.
    let mut found = (host, 443).to_socket_addrs().map_err(|_| offline())?;
    let ip = found.next().ok_or_else(offline)?.ip();
    if !public(&ip) {
        return Err("Unsafe TONE3000 address".into());
    }
    config += &format!("{host}:443:{ip}\"\n");
    if let Some(t) = token {
        config += &format!(
            "header = \"Authorization: Bearer {}\"\n",
            t.replace(['"', '\\', '\n', '\r'], "")
        );
    }
    if let Some(f) = form {
        config += &format!("data = \"{f}\"\n");
    }
    let mut child = Command::new("curl")
        .args([
            "--disable",
            "--silent",
            "--proto",
            "=https",
            "--max-time",
            "30",
        ])
        .args([
            "--max-filesize",
            &LIMIT.to_string(),
            "--user-agent",
            "Mozilla/5.0",
        ])
        .args([
            "--write-out",
            "\n%{http_code} %{redirect_url}",
            "--config",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("curl: {e}"))?;
    if let Some(mut i) = child.stdin.take() {
        i.write_all(config.as_bytes()).map_err(|_| offline())?;
    }
    let out = child.wait_with_output().map_err(|_| offline())?;
    let mut body = out.stdout;
    let end = body.iter().rposition(|b| *b == b'\n').ok_or_else(offline)?;
    let tail = String::from_utf8_lossy(&body[end + 1..]).into_owned();
    body.truncate(end);
    let (status, redirect) = tail.split_once(' ').unwrap_or((&tail, ""));
    if !out.status.success() || body.len() > LIMIT {
        return Err(offline());
    }
    Ok(Reply {
        status: status.parse().unwrap_or(0),
        redirect: redirect.into(),
        body,
    })
}

impl Cloud {
    pub fn new(data: &Path) -> Self {
        let file = data.join("tone3000-session.json");
        let v: Value = std::fs::read(&file)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or(Value::Null);
        Self {
            file,
            client: text(&v["client"]),
            access: text(&v["access"]),
            refresh: text(&v["refresh"]),
            expires: v["expires"].as_u64().unwrap_or(0),
            pending: None,
        }
    }
    fn save(&self) -> Result<(), String> {
        use std::os::unix::fs::OpenOptionsExt;
        if self.access.is_empty() {
            let _ = std::fs::remove_file(&self.file);
            return Ok(());
        }
        let new = self.file.with_extension("part");
        let v = json!({"client": self.client, "access": self.access, "refresh": self.refresh,
            "expires": self.expires});
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create(true).truncate(true).mode(0o600);
        o.open(&new)
            .and_then(|mut f| f.write_all(v.to_string().as_bytes()))
            .and_then(|_| std::fs::rename(&new, &self.file))
            .map_err(|e| e.to_string())
    }
    fn forget(&mut self) -> Result<(), String> {
        self.access.clear();
        self.refresh.clear();
        self.pending = None;
        self.save()
    }
    fn sign(&mut self, v: &Value) -> Result<(), String> {
        self.access = text(&v["access_token"]);
        if self.access.is_empty() {
            return Err("Authorization failed".into());
        }
        if v["refresh_token"].is_string() {
            self.refresh = text(&v["refresh_token"]);
        }
        self.expires = now() + v["expires_in"].as_u64().unwrap_or(3600);
        self.save()
    }
    fn oauth(&self, path: &str, form: &[(&str, &str)]) -> Result<Value, String> {
        let form: Vec<_> = form
            .iter()
            .map(|(k, v)| format!("{k}={}", escape(v)))
            .collect();
        let r = curl(&format!("{BASE}{path}"), Some(&form.join("&")), None)?;
        let v: Value = serde_json::from_slice(&r.body).unwrap_or(Value::Null);
        if r.status == 200 || v["error"].is_string() {
            Ok(v)
        } else {
            Err(format!("TONE3000 HTTP {}", r.status))
        }
    }
    fn token(&mut self) -> Result<String, String> {
        if self.access.is_empty() {
            return Err("Connect to TONE3000 first".into());
        }
        if now() + 30 >= self.expires {
            let form = [
                ("grant_type", "refresh_token"),
                ("refresh_token", self.refresh.as_str()),
                ("client_id", self.client.as_str()),
            ];
            let v = self.oauth("oauth/token", &form)?;
            if self.sign(&v).is_err() {
                self.forget()?;
                return Err("Session expired; reconnect".into());
            }
        }
        Ok(self.access.clone())
    }
    fn api(&mut self, path: &str) -> Result<Value, String> {
        let token = self.token()?;
        let r = curl(&format!("{BASE}{path}"), None, Some(&token))?;
        if r.status != 200 {
            return Err(format!("TONE3000 HTTP {}", r.status));
        }
        serde_json::from_slice(&r.body).map_err(|_| "Unexpected answer from TONE3000".into())
    }
    /// The token only goes to TONE3000, not to the stores it redirects to.
    fn fetch(&mut self, url: &str) -> Result<Vec<u8>, String> {
        let token = self.token()?;
        let mut url = url.to_string();
        if !host(&url).is_some_and(|h| OWN.contains(&h)) {
            return Err("Unsupported TONE3000 download host".into());
        }
        let mut trusted = true;
        for _ in 0..6 {
            trusted &= host(&url).is_some_and(|h| OWN.contains(&h));
            let r = curl(&url, None, trusted.then_some(token.as_str()))?;
            match r.status {
                200 => return Ok(r.body),
                301 | 302 | 303 | 307 | 308 => url = r.redirect,
                s => return Err(format!("TONE3000 HTTP {s}")),
            }
        }
        Err("Too many redirects".into())
    }

    pub fn action(&mut self, op: &str, v: &Value) -> Result<Value, String> {
        let number = |key: &str| {
            let n = v[key].as_u64().or_else(|| v[key].as_str()?.parse().ok());
            n.filter(|n| *n > 0).ok_or(format!("Invalid {key}"))
        };
        let page = number("page").unwrap_or(1).min(100);
        let pick = |v: &Value, keys: &[&str]| -> Value {
            let rows = v["data"].as_array().map(Vec::as_slice).unwrap_or(&[]);
            let row = |r: &Value| -> Value {
                keys.iter()
                    .map(|k| (k.to_string(), r[*k].clone()))
                    .collect::<serde_json::Map<_, _>>()
                    .into()
            };
            json!({"data": rows.iter().map(row).collect::<Vec<_>>()})
        };
        match op {
            "status" => Ok(json!({"connected": !self.access.is_empty()})),
            "disconnect" => {
                self.client.clear();
                self.forget()?;
                Ok(json!({"connected": false}))
            }
            "connect" => {
                let client = text(&v["client_id"]).trim().to_string();
                if client.is_empty() || client.len() > 256 || client.starts_with("t3k_cs_") {
                    return Err("Enter a publishable key, not a secret key".into());
                }
                let r = self.oauth("oauth/device_authorization", &[("client_id", &client)])?;
                let (code, life) = (text(&r["device_code"]), r["expires_in"].as_u64());
                let life = life
                    .filter(|_| !code.is_empty())
                    .ok_or("Authorization failed")?;
                let interval = r["interval"].as_u64().unwrap_or(5).clamp(5, 60);
                self.forget()?;
                self.client = client;
                self.pending = Some(Pending {
                    code,
                    until: Instant::now() + Duration::from_secs(life.min(3600)),
                    interval,
                    next: Instant::now() + Duration::from_secs(interval),
                });
                Ok(json!({"user_code": r["user_code"], "interval": interval, "expires_in": life}))
            }
            "poll" => {
                let live = self.pending.take().filter(|p| Instant::now() < p.until);
                let mut p = live.ok_or("Code expired; connect again")?;
                let mut wait = json!({"connected": false, "interval": p.interval});
                if Instant::now() >= p.next {
                    let form = [
                        ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                        ("device_code", p.code.as_str()),
                        ("client_id", self.client.as_str()),
                    ];
                    let r = self.oauth("oauth/token", &form)?;
                    match r["error"].as_str() {
                        Some("authorization_pending") => {}
                        Some("slow_down") => p.interval += 5,
                        _ => {
                            self.sign(&r)?;
                            return Ok(json!({"connected": true}));
                        }
                    }
                    p.next = Instant::now() + Duration::from_secs(p.interval);
                    wait["interval"] = p.interval.into();
                }
                self.pending = Some(p);
                Ok(wait)
            }
            "tones" => {
                let mode = v["mode"].as_str().unwrap_or("favorited");
                let path = match mode {
                    "latest" | "trending" => format!("tones/{mode}"),
                    "favorited" | "downloaded" | "created" => {
                        format!("tones/{mode}?page={page}&page_size=20")
                    }
                    _ => return Err("Invalid library".into()),
                };
                let r = self.api(&path)?;
                Ok(pick(
                    &r,
                    &["id", "title", "user", "format", "license", "url"],
                ))
            }
            "models" => {
                let tone = number("tone_id")?;
                let kind = v["architecture"].as_str().unwrap_or("2");
                if !["1", "2"].contains(&kind) {
                    return Err("Invalid model selection".into());
                }
                let r = self.api(&format!(
                    "models?tone_id={tone}&architecture={kind}&page={page}&page_size=50"
                ))?;
                Ok(pick(&r, &["id", "name", "architecture_version"]))
            }
            _ => Err("Unknown TONE3000 action".into()),
        }
    }

    pub fn download(&mut self, v: &Value) -> Result<Download, String> {
        let id = v["model_id"].as_u64();
        let id = id
            .or_else(|| v["model_id"].as_str()?.parse().ok())
            .ok_or("Invalid model ID")?;
        let model = self.api(&format!("models/{id}"))?;
        let tone = model["tone_id"].as_u64().ok_or("Unexpected answer")?;
        let extension = match self.api(&format!("tones/{tone}"))?["format"].as_str() {
            Some("nam") => "nam",
            Some("ir") => "wav",
            _ => return Err("Unsupported tone format".into()),
        };
        let clean: String = text(&model["name"])
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || " .()+@-_".contains(c) {
                    c
                } else {
                    '_'
                }
            })
            .take(100)
            .collect();
        let clean = clean.trim_matches([' ', '.']);
        let title = if clean.is_empty() { "Model" } else { clean };
        Ok(Download {
            name: format!("TONE3000/{id} - {title}.{extension}"),
            data: self.fetch(&text(&model["model_url"]))?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_safe_addresses() {
        assert_eq!(
            host("https://files.tone3000.com/a?b"),
            Some("files.tone3000.com")
        );
        for bad in [
            "http://a.com",
            "https://u@a.com/",
            "https://a.com:22/",
            "https://",
            "file:///x",
        ] {
            assert_eq!(host(bad), None, "{bad}");
        }
        for ip in [
            "127.0.0.1",
            "10.0.0.1",
            "192.168.1.1",
            "169.254.1.1",
            "100.64.0.1",
            "::1",
            "fe80::1",
            "fd00::1",
        ] {
            assert!(!public(&ip.parse().unwrap()), "{ip}");
        }
        assert!(public(&"1.1.1.1".parse().unwrap()));
    }
}

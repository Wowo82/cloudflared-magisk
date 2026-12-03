use std::env;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone)]
struct Row {
    host: String,
    path: String,
    service: String,
    up: bool,
    ms: u128,
    code: Option<u16>,
}

struct App {
    log: PathBuf,
    ver: String,
    upd: String,
    cache: Mutex<Option<(Instant, Vec<Row>)>>,
}

fn read_tail(path: &PathBuf, max: u64) -> Option<String> {
    let mut f = File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let start = len.saturating_sub(max);
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut buf = Vec::with_capacity((len - start) as usize);
    f.read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).to_string())
}

fn last_config(text: &str) -> Option<String> {
    let key = "Updated to new configuration config=";
    let idx = text.rfind(key)?;
    let rest = &text[idx + key.len()..];
    let end = rest.find(", version=").unwrap_or(rest.len());
    let raw = rest[..end].trim();
    let raw = raw.strip_prefix('"').unwrap_or(raw);
    let raw = raw.strip_suffix('"').unwrap_or(raw);
    Some(raw.replace("\\\"", "\"").replace("\\\\", "\\"))
}

fn field(obj: &str, key: &str) -> Option<String> {
    let pat = format!("\"{}\":\"", key);
    let i = obj.find(&pat)? + pat.len();
    let mut out = String::new();
    let mut esc = false;
    for c in obj[i..].chars() {
        if esc {
            out.push(c);
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else if c == '"' {
            break;
        } else {
            out.push(c);
        }
    }
    Some(out)
}

fn parse_rules(cfg: &str) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    let start = match cfg.find("\"ingress\":[") {
        Some(i) => i + "\"ingress\":[".len(),
        None => return out,
    };
    let bytes = cfg.as_bytes();
    let mut depth = 0i32;
    let mut obj_start = 0usize;
    let mut i = start;
    while i < bytes.len() {
        match bytes[i] {
            b'{' => {
                if depth == 0 {
                    obj_start = i;
                }
                depth += 1;
            }
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    let obj = &cfg[obj_start..=i];
                    let host = field(obj, "hostname").unwrap_or_default();
                    let service = field(obj, "service").unwrap_or_default();
                    let path = field(obj, "path").unwrap_or_default();
                    if !host.is_empty() && !service.is_empty() {
                        out.push((host, path, service));
                    }
                }
            }
            b']' if depth == 0 => break,
            _ => {}
        }
        i += 1;
    }
    out
}

fn split_target(service: &str) -> Option<(String, String, u16)> {
    let i = service.find("://")?;
    let scheme = &service[..i];
    if scheme == "http_status" {
        return None;
    }
    let rest = &service[i + 3..];
    let hostport = rest.split('/').next().unwrap_or(rest);
    let (h, p) = hostport.rsplit_once(':')?;
    let port: u16 = p.parse().ok()?;
    let host = if h == "localhost" { "127.0.0.1" } else { h };
    Some((scheme.to_string(), host.to_string(), port))
}

fn probe(service: &str) -> (bool, u128, Option<u16>) {
    let (scheme, host, port) = match split_target(service) {
        Some(v) => v,
        None => return (false, 0, None),
    };
    let addr = format!("{}:{}", host, port);
    let started = Instant::now();
    let Ok(addrs) = addr.to_socket_addrs() else {
        return (false, 0, None);
    };
    for sa in addrs.take(4) {
        let Ok(mut s) = TcpStream::connect_timeout(&sa, Duration::from_millis(600)) else {
            continue;
        };
        if scheme == "https" {
            return (true, started.elapsed().as_millis(), None);
        }
        let _ = s.set_read_timeout(Some(Duration::from_millis(1200)));
        let _ = s.set_write_timeout(Some(Duration::from_millis(600)));
        let req = format!(
            "GET / HTTP/1.0\r\nHost: {}:{}\r\nUser-Agent: cf-webui\r\nAccept: */*\r\nConnection: close\r\n\r\n",
            host, port
        );
        if s.write_all(req.as_bytes()).is_err() {
            return (true, started.elapsed().as_millis(), None);
        }
        let mut buf = [0u8; 160];
        match s.read(&mut buf) {
            Ok(n) if n > 0 => {
                let text = String::from_utf8_lossy(&buf[..n]);
                let code = text
                    .split_whitespace()
                    .nth(1)
                    .and_then(|c| c.parse::<u16>().ok());
                return (code.is_some(), started.elapsed().as_millis(), code);
            }
            _ => return (true, started.elapsed().as_millis(), None),
        }
    }
    (false, started.elapsed().as_millis(), None)
}

impl App {
    fn rows(&self) -> Vec<Row> {
        {
            let guard = self.cache.lock().unwrap();
            if let Some((t, rows)) = guard.as_ref() {
                if t.elapsed() < Duration::from_secs(3) {
                    return rows.clone();
                }
            }
        }
        let cfg = read_tail(&self.log, 512 * 1024)
            .and_then(|t| last_config(&t))
            .unwrap_or_default();
        let parsed = parse_rules(&cfg);
        let mut rows = Vec::with_capacity(parsed.len());
        thread::scope(|sc| {
            let handles: Vec<_> = parsed
                .iter()
                .map(|(host, path, service)| {
                    sc.spawn(move || {
                        let (up, ms, code) = probe(service);
                        Row {
                            host: host.clone(),
                            path: path.clone(),
                            service: service.clone(),
                            up,
                            ms,
                            code,
                        }
                    })
                })
                .collect();
            for h in handles {
                if let Ok(r) = h.join() {
                    rows.push(r);
                }
            }
        });
        *self.cache.lock().unwrap() = Some((Instant::now(), rows.clone()));
        rows
    }

    fn json(&self) -> String {
        let rows = self.rows();
        let up = rows.iter().filter(|r| r.up).count();
        let mut s = String::from("{\"ok\":true,\"total\":");
        s.push_str(&rows.len().to_string());
        s.push_str(",\"up\":");
        s.push_str(&up.to_string());
        s.push_str(",\"ts\":\"");
        s.push_str(&clock());
        s.push_str("\",\"ver\":\"");
        s.push_str(&esc(&self.ver));
        s.push_str("\",\"upd\":\"");
        s.push_str(&esc(&self.upd));
        s.push_str("\",\"rules\":[");
        for (i, r) in rows.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push_str("{\"h\":\"");
            s.push_str(&esc(&r.host));
            s.push_str("\",\"p\":\"");
            s.push_str(&esc(&r.path));
            s.push_str("\",\"v\":\"");
            s.push_str(&esc(&r.service));
            s.push_str("\",\"up\":");
            s.push_str(if r.up { "true" } else { "false" });
            s.push_str(",\"ms\":");
            s.push_str(&r.ms.to_string());
            s.push_str(",\"code\":");
            match r.code {
                Some(c) => s.push_str(&c.to_string()),
                None => s.push_str("null"),
            }
            s.push('}');
        }
        s.push_str("]}");
        s
    }

    fn log_json(&self) -> String {
        let txt = read_tail(&self.log, 128 * 1024).unwrap_or_default();
        let clean = strip_ansi(&txt);
        let lines: Vec<&str> = clean.lines().collect();
        let start = lines.len().saturating_sub(120);
        let body = lines[start..].join("\n");
        format!("{{\"ok\":true,\"lines\":\"{}\"}}", esc(&body))
    }
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\u{1b}' {
            if it.peek() == Some(&'[') {
                it.next();
                while let Some(&n) = it.peek() {
                    it.next();
                    if n.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

fn esc(v: &str) -> String {
    let mut o = String::with_capacity(v.len());
    for c in v.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            _ => o.push(c),
        }
    }
    o
}

fn clock() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
        + 8 * 3600;
    format!("{:02}:{:02}:{:02}", (secs / 3600) % 24, (secs / 60) % 60, secs % 60)
}

fn respond(stream: &mut TcpStream, ctype: &str, body: &str) {
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        ctype,
        body.as_bytes().len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body.as_bytes());
    let _ = stream.flush();
}

fn handle(mut stream: TcpStream, app: Arc<App>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut buf = [0u8; 4096];
    let n = stream.read(&mut buf).unwrap_or(0);
    if n == 0 {
        return;
    }
    let req = String::from_utf8_lossy(&buf[..n]);
    let line = req.lines().next().unwrap_or("");
    let path = line.split_whitespace().nth(1).unwrap_or("/");
    let path = path.split('?').next().unwrap_or("/");
    match path {
        "/" | "/index.html" => respond(&mut stream, "text/html; charset=utf-8", INDEX),
        "/api/ingress" => respond(&mut stream, "application/json; charset=utf-8", &app.json()),
        "/api/log" => respond(&mut stream, "application/json; charset=utf-8", &app.log_json()),
        "/health" => respond(&mut stream, "text/plain", "ok"),
        _ => {
            let body = "not found";
            let head = format!(
                "HTTP/1.1 404 Not Found\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(body.as_bytes());
        }
    }
}

fn main() {
    let exe_dir = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|v| v.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("/data/adb/modules/cloudflared_tunnel"));
    let log = env::var("CF_LOG")
        .map(PathBuf::from)
        .unwrap_or_else(|_| exe_dir.join("cloudflared.log"));
    let port: u16 = env::var("CF_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8088);

    let prop = std::fs::read_to_string(exe_dir.join("module.prop")).unwrap_or_default();
    let field = |key: &str| {
        prop.lines()
            .find(|l| l.starts_with(key))
            .map(|l| l.trim_start_matches(key).trim().to_string())
            .unwrap_or_default()
    };
    let ver = field("version=");
    let upd = field("updateJson=");

    let app = Arc::new(App { log, ver, upd, cache: Mutex::new(None) });
    let listener = match TcpListener::bind(("0.0.0.0", port)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("bind {} failed: {}", port, e);
            std::process::exit(1);
        }
    };
    for stream in listener.incoming() {
        match stream {
            Ok(s) => {
                let a = app.clone();
                thread::spawn(move || handle(s, a));
            }
            Err(_) => continue,
        }
    }
}

const INDEX: &str = r##"<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<meta name="theme-color" content="#ffffff">
<title>Cloudflare Tunnel</title>
<style>
  :root{--bg:#f4f5f7;--card:#fff;--line:#ecedf1;--txt:#111827;--dim:#6b7280;
    --ok:#16a34a;--okbg:#e9f7ef;--bad:#dc2626;--badbg:#fdecec;--brand:#f6821f}
  *{box-sizing:border-box;-webkit-tap-highlight-color:transparent}
  html,body{margin:0;background:var(--bg);color:var(--txt)}
  body{font:14px/1.5 -apple-system,BlinkMacSystemFont,"Segoe UI","PingFang SC","Microsoft YaHei",sans-serif;
    padding-bottom:calc(76px + env(safe-area-inset-bottom))}
  .bar{position:sticky;top:0;z-index:10;display:flex;align-items:center;gap:11px;padding:12px 16px;
    background:rgba(255,255,255,.94);backdrop-filter:blur(12px);border-bottom:1px solid var(--line)}
  .logo{width:38px;height:38px;border-radius:11px;flex:none;display:flex;align-items:center;justify-content:center;
    background:linear-gradient(135deg,#fbad41,#f6821f);box-shadow:0 2px 6px rgba(246,130,31,.28)}
  .logo svg{width:23px;height:23px}
  h1{margin:0;font-size:16px;font-weight:650;letter-spacing:.1px}
  .sub{font-size:12px;color:var(--dim);margin-top:1px}
  .icon{margin-left:auto;width:34px;height:34px;border:0;border-radius:10px;background:#f3f4f6;color:#4b5563;
    display:flex;align-items:center;justify-content:center}
  .icon svg{width:18px;height:18px;fill:none;stroke:currentColor;stroke-width:2;stroke-linecap:round;stroke-linejoin:round}
  main{max-width:640px;margin:0 auto;padding:14px 14px 8px}
  section[hidden]{display:none}
  .card{background:var(--card);border:1px solid var(--line);border-radius:16px;box-shadow:0 1px 2px rgba(16,24,40,.03)}
  .hero{display:flex;padding:16px 8px;margin-bottom:12px}
  .kpi{flex:1;text-align:center;position:relative}
  .kpi+.kpi:before{content:"";position:absolute;left:0;top:6px;bottom:6px;width:1px;background:var(--line)}
  .num{font-size:26px;font-weight:700;line-height:1.15;font-variant-numeric:tabular-nums}
  .num.ok{color:var(--ok)}.num.bad{color:var(--bad)}
  .lab{font-size:11px;color:var(--dim);margin-top:3px}
  .info{padding:4px 14px;margin-bottom:4px}
  .line{display:flex;align-items:center;justify-content:space-between;gap:12px;padding:10px 0;
    border-bottom:1px solid var(--line);font-size:13px}
  .line:last-child{border-bottom:0}
  .line span{color:var(--dim)}
  .line b{font-weight:550;text-align:right;word-break:break-all}
  .line.wrap{flex-direction:column;align-items:flex-start;gap:4px}
  .line.wrap b{text-align:left;font-weight:400;font-size:11.5px;line-height:1.6;
    font-family:ui-monospace,Menlo,monospace;color:#4b5563}
  .secttl{display:flex;align-items:center;gap:8px;margin:18px 4px 10px;font-size:13px;font-weight:600;color:#374151}
  .secttl a{margin-left:auto;font-weight:500;font-size:12px;color:#2563eb;text-decoration:none}
  .chip{font-size:11px;font-weight:600;color:#6b7280;background:#eceef2;border-radius:999px;padding:1px 7px}
  .rule{display:flex;align-items:center;gap:10px;background:var(--card);border:1px solid var(--line);
    border-radius:14px;padding:12px 14px;margin-bottom:9px;box-shadow:0 1px 2px rgba(16,24,40,.03)}
  .rule:active{background:#fafafa}
  .meta{min-width:0;flex:1}
  .host{font-size:14px;font-weight:600;word-break:break-all}
  .path{margin-left:6px;font:11.5px/1 ui-monospace,Menlo,monospace;color:#2563eb;background:#eff6ff;
    border-radius:6px;padding:2px 5px;vertical-align:1px}
  .svc{margin-top:3px;font:11px/1.4 ui-monospace,Menlo,monospace;color:var(--dim);word-break:break-all}
  .pill{flex:none;font-size:11px;font-weight:600;padding:4px 9px;border-radius:999px;white-space:nowrap}
  .pill.ok{color:#15803d;background:var(--okbg)}
  .pill.warn{color:#b45309;background:#fef3c7}
  .pill.tcp{color:#475569;background:#eef2f7}
  .pill.bad{color:#b91c1c;background:var(--badbg)}
  .empty{padding:22px;text-align:center;color:var(--dim);font-size:12.5px;
    background:var(--card);border:1px dashed #e2e5ea;border-radius:14px}
  .note{margin:12px 4px;font-size:11.5px;line-height:1.7;color:#9aa1ab}
  .mini{margin-left:auto;font-size:12px;color:#2563eb;background:none;border:0;padding:0}
  .log{margin:0;background:#fff;border:1px solid var(--line);border-radius:14px;padding:12px;
    font:11px/1.6 ui-monospace,Menlo,monospace;color:#374151;white-space:pre-wrap;word-break:break-all;
    max-height:calc(100vh - 210px);overflow:auto}
  .about{padding:22px 16px 16px;text-align:center}
  .logo.big{width:56px;height:56px;border-radius:16px;margin:0 auto 12px}
  .logo.big svg{width:34px;height:34px}
  .about h2{margin:0;font-size:17px;font-weight:650}
  .ver{color:var(--dim);font-size:12px;margin:4px 0 14px;font-family:ui-monospace,Menlo,monospace}
  .about .line{text-align:left}
  .about .note{text-align:left;margin:14px 0 0}
  .tabbar{position:fixed;left:0;right:0;bottom:0;z-index:20;display:flex;gap:2px;
    padding:7px 6px calc(7px + env(safe-area-inset-bottom));background:rgba(255,255,255,.96);
    backdrop-filter:blur(14px);border-top:1px solid var(--line)}
  .tabbar button{flex:1;display:flex;flex-direction:column;align-items:center;gap:3px;border:0;background:none;
    color:#9aa1ab;font-size:10px;padding:4px 0;border-radius:10px}
  .tabbar button svg{width:22px;height:22px;fill:none;stroke:currentColor;stroke-width:1.8;
    stroke-linecap:round;stroke-linejoin:round}
  .tabbar button.on{color:#16a34a}
  .toast{position:fixed;left:50%;bottom:calc(94px + env(safe-area-inset-bottom));transform:translate(-50%,6px);
    background:rgba(17,24,39,.92);color:#fff;font-size:12.5px;padding:8px 14px;border-radius:10px;
    opacity:0;pointer-events:none;transition:.18s;max-width:82vw;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  .toast.show{opacity:1;transform:translate(-50%,0)}
</style>
</head>
<body>
<header class="bar">
  <div class="logo"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M17.6 18H7.3A4.3 4.3 0 0 1 7 9.5a5.6 5.6 0 0 1 10.7 1.2 3.6 3.6 0 0 1-.1 7.3Z" fill="#fff"/></svg></div>
  <div class="title">
    <h1>Cloudflare Tunnel</h1>
    <div class="sub" id="sub">读取中…</div>
  </div>
  <button class="icon" id="refresh" aria-label="刷新">
    <svg viewBox="0 0 24 24"><path d="M20 12a8 8 0 1 1-2.4-5.7"/><path d="M20 4.5V10h-5.5"/></svg>
  </button>
</header>

<main>
  <section data-tab="home">
    <div class="card hero">
      <div class="kpi"><div class="num" id="kTotal">–</div><div class="lab">入口</div></div>
      <div class="kpi"><div class="num ok" id="kUp">–</div><div class="lab">在线</div></div>
      <div class="kpi"><div class="num bad" id="kDown">–</div><div class="lab">离线</div></div>
    </div>
    <div class="card info">
      <div class="line"><span>最后刷新</span><b id="ts">--</b></div>
      <div class="line"><span>访问范围</span><b>仅本机局域网</b></div>
      <div class="line"><span>数据来源</span><b>cloudflared.log</b></div>
    </div>
    <div class="secttl">最近入口<a href="#rules">全部</a></div>
    <div id="homeList"></div>
  </section>

  <section data-tab="rules" hidden>
    <div class="secttl">全部入口<span class="chip" id="chip">0</span></div>
    <div id="allList"></div>
    <p class="note">状态码由面板直接向目标端口发 HTTP 请求得到：2xx/3xx 正常，4xx 服务在但需要鉴权，5xx 服务异常；https 目标只做端口探测。点卡片可复制域名。</p>
  </section>

  <section data-tab="logs" hidden>
    <div class="secttl">cloudflared.log<button class="mini" id="logRefresh">刷新</button></div>
    <pre class="log" id="log">加载中…</pre>
  </section>

  <section data-tab="about" hidden>
    <div class="card about">
      <div class="logo big"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M17.6 18H7.3A4.3 4.3 0 0 1 7 9.5a5.6 5.6 0 0 1 10.7 1.2 3.6 3.6 0 0 1-.1 7.3Z" fill="#fff"/></svg></div>
      <h2>Cloudflare Tunnel</h2>
      <div class="ver" id="ver">—</div>
      <div class="line"><span>运行方式</span><b>Magisk 模块 · 开机自启</b></div>
      <div class="line"><span>面板端口</span><b id="port">8088</b></div>
      <div class="line"><span>刷新间隔</span><b>3 秒</b></div>
      <div class="line wrap"><span>更新源</span><b id="upd">未配置</b></div>
      <div class="line"><span>访问范围</span><b>仅本机局域网</b></div>
      <p class="note">只读面板，没有写入接口。状态来自手机本机对目标端口的探测：HTTP 服务取状态码，https 与 tcp 服务只判断端口连通（600ms 连接超时）。</p>
    </div>
  </section>
</main>

<nav class="tabbar">
  <button data-go="home" class="on"><svg viewBox="0 0 24 24"><path d="M4 10.5 12 4l8 6.5"/><path d="M6 9.8V20h12V9.8"/></svg><span>概览</span></button>
  <button data-go="rules"><svg viewBox="0 0 24 24"><path d="M9 6h11M9 12h11M9 18h11"/><circle cx="4.5" cy="6" r="1.1"/><circle cx="4.5" cy="12" r="1.1"/><circle cx="4.5" cy="18" r="1.1"/></svg><span>规则</span></button>
  <button data-go="logs"><svg viewBox="0 0 24 24"><path d="M7 3h7l4 4v14H7z"/><path d="M14 3v4h4"/><path d="M10 12h6M10 16h6"/></svg><span>日志</span></button>
  <button data-go="about"><svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="8.5"/><path d="M12 11v5"/><circle cx="12" cy="8" r=".9"/></svg><span>关于</span></button>
</nav>
<div class="toast" id="toast"></div>
<script>
const $ = s => document.querySelector(s);
const $$ = s => Array.from(document.querySelectorAll(s));
let D = { rules: [] };
let logTimer = null;
const esc = s => String(s).replace(/[&<>"]/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));

function pill(r){
  if (!r.up) return '<span class="pill bad">离线</span>';
  const ms = r.ms < 1 ? '&lt;1ms' : r.ms + 'ms';
  if (r.code === null || r.code === undefined)
    return '<span class="pill tcp">端口通 ' + ms + '</span>';
  const cls = r.code < 400 ? 'ok' : (r.code < 500 ? 'warn' : 'bad');
  return '<span class="pill ' + cls + '">' + r.code + ' · ' + ms + '</span>';
}
function card(r){
  return '<div class="rule" data-h="' + esc(r.h) + '">' +
    '<div class="meta"><div class="host">' + esc(r.h) + (r.p ? '<span class="path">' + esc(r.p) + '</span>' : '') + '</div>' +
    '<div class="svc">' + esc(r.v) + '</div></div>' + pill(r) + '</div>';
}
function render(){
  const rs = D.rules || [];
  const up = rs.filter(r => r.up).length;
  $('#kTotal').textContent = rs.length;
  $('#kUp').textContent = up;
  $('#kDown').textContent = rs.length - up;
  $('#sub').textContent = rs.length ? (rs.length + ' 条入口 · ' + up + ' 在线') : '暂无入口';
  $('#ts').textContent = D.ts || '--';
  $('#chip').textContent = rs.length;
  $('#ver').textContent = D.ver || '—';
  $('#upd').textContent = D.upd || '未配置';
  const empty = '<div class="empty">还没有 ingress 规则</div>';
  $('#homeList').innerHTML = rs.slice(0, 3).map(card).join('') || empty;
  $('#allList').innerHTML = rs.map(card).join('') || empty;
}
async function pull(){
  try{
    const r = await fetch('/api/ingress?_=' + Date.now(), { cache: 'no-store' });
    D = await r.json();
    render();
  }catch(e){ $('#sub').textContent = '面板离线'; }
}
function copyText(s, cb){
  if (navigator.clipboard && window.isSecureContext){
    navigator.clipboard.writeText(s).then(() => cb(true), () => cb(false));
    return;
  }
  try{
    const ta = document.createElement('textarea');
    ta.value = s; ta.style.position = 'fixed'; ta.style.opacity = '0';
    document.body.appendChild(ta); ta.select();
    const ok = document.execCommand('copy');
    ta.remove(); cb(ok);
  }catch(e){ cb(false); }
}
function toast(msg){
  const t = $('#toast');
  t.textContent = msg; t.classList.add('show');
  clearTimeout(t._t); t._t = setTimeout(() => t.classList.remove('show'), 1500);
}
async function loadLog(toBottom){
  const el = $('#log');
  const near = el.scrollHeight - el.scrollTop - el.clientHeight < 50;
  try{
    const r = await fetch('/api/log?_=' + Date.now(), { cache: 'no-store' });
    const d = await r.json();
    el.textContent = d.lines || '(空)';
    if (toBottom || near) el.scrollTop = el.scrollHeight;
  }catch(e){ el.textContent = '读取失败'; }
}
function setTab(t){
  $$('section[data-tab]').forEach(s => { s.hidden = s.dataset.tab !== t; });
  $$('.tabbar button').forEach(b => b.classList.toggle('on', b.dataset.go === t));
  if (t === 'logs'){
    loadLog(true);
    if (!logTimer) logTimer = setInterval(() => loadLog(false), 3000);
  }else{
    clearInterval(logTimer); logTimer = null;
  }
}
function route(){
  const t = (location.hash || '#home').slice(1);
  setTab(['home','rules','logs','about'].indexOf(t) >= 0 ? t : 'home');
}
document.addEventListener('click', e => {
  const go = e.target.closest('[data-go]');
  if (go){ location.hash = '#' + go.dataset.go; return; }
  const rule = e.target.closest('.rule');
  if (rule){
    const h = rule.dataset.h;
    copyText(h, ok => toast(ok ? '已复制 ' + h : h));
  }
});
$('#refresh').onclick = () => { pull(); toast('已刷新'); };
$('#logRefresh').onclick = () => { loadLog(true); };
window.addEventListener('hashchange', route);
$('#port').textContent = location.port || '80';
route();
pull();
setInterval(pull, 3000);
</script>
</body>
</html>
"##;

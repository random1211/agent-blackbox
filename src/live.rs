use std::collections::hash_map::RandomState;
use std::collections::HashMap;
use std::fs;
use std::hash::{BuildHasher, Hasher};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::Result;
use serde_json::{json, Value};

use crate::shadow::Shadow;
use crate::team::{self, Touch};
use crate::{history, receipt, report, rules, score, store, tasks};

const PAGE: &str = include_str!("../assets/live.html");
const ACTIVE_MS: u64 = 120_000;
const RECENT_MS: u64 = 6 * 60 * 60 * 1000;

type Session = (Vec<Touch>, Vec<u64>);

/// Who touched what per log, redone only when the log grows.
#[derive(Default)]
struct Cache(HashMap<PathBuf, (u64, Session)>);

pub fn run(roots: &[PathBuf]) -> Result<()> {
    // only this machine can connect, and only with the token in the link
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    let token = token();
    let url = format!("http://127.0.0.1:{port}/?t={token}");

    println!("Live view: {url}\nPress Ctrl+C to stop.");
    report::open(&url);

    let mut cache = Cache::default();
    for stream in listener.incoming().flatten() {
        let _ = handle(stream, roots, port, &token, &mut cache);
    }
    Ok(())
}

fn token() -> String {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    (0..2)
        .map(|_| {
            let mut hasher = RandomState::new().build_hasher();
            hasher.write_u128(nanos);
            format!("{:016x}", hasher.finish())
        })
        .collect()
}

fn handle(mut stream: TcpStream, roots: &[PathBuf], port: u16, token: &str, cache: &mut Cache) -> Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;

    let mut buf = [0u8; 8192];
    let mut len = 0;
    while len < buf.len() {
        let n = stream.read(&mut buf[len..])?;
        len += n;
        if n == 0 || buf[..len].windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
    }

    let request = String::from_utf8_lossy(&buf[..len]).into_owned();
    let mut lines = request.lines();
    let mut first = lines.next().unwrap_or("").split_whitespace();
    let (method, target) = (first.next().unwrap_or(""), first.next().unwrap_or(""));
    let host = lines
        .find_map(|l| l.strip_prefix("Host: ").or_else(|| l.strip_prefix("host: ")))
        .unwrap_or("");
    let (path, query) = target.split_once('?').unwrap_or((target, ""));

    // checking the host stops a web page from reaching us through DNS tricks
    let host_ok = host == format!("127.0.0.1:{port}") || host == format!("localhost:{port}");
    let token_ok = query.split('&').any(|pair| pair == format!("t={token}"));
    if method != "GET" || !host_ok || !token_ok {
        return respond(&mut stream, "403 Forbidden", "text/plain", "forbidden");
    }

    match path {
        "/" => respond(&mut stream, "200 OK", "text/html; charset=utf-8", PAGE),
        "/data" => {
            let body = snapshot(roots, cache).to_string();
            respond(&mut stream, "200 OK", "application/json", &body)
        }
        _ => respond(&mut stream, "404 Not Found", "text/plain", "not found"),
    }
}

fn respond(stream: &mut TcpStream, status: &str, kind: &str, body: &str) -> Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
         X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n\
         Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    )?;
    Ok(())
}

fn session_for(cache: &mut Cache, root: &Path, log: &Path, shadow: Option<&Shadow>) -> Session {
    let size = fs::metadata(log).map_or(0, |m| m.len());
    if let Some((seen, session)) = cache.0.get(log) {
        if *seen == size {
            return session.clone();
        }
    }
    let session = team::session_touches(root, log, shadow);
    cache.0.insert(log.to_path_buf(), (size, session.clone()));
    session
}

fn snapshot(roots: &[PathBuf], cache: &mut Cache) -> Value {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let mut lanes: Vec<(u64, Value)> = Vec::new();
    let mut touches = Vec::new();

    for root in roots {
        let shadow = Shadow::open(root);
        let logs = store::logs(root).unwrap_or_default();
        let sessions: Vec<Session> = logs
            .iter()
            .take(12)
            .map(|log| session_for(cache, root, log, shadow.as_ref()))
            .collect();
        touches.extend(team::settle(&sessions));

        for log in logs.iter().take(12) {
            lanes.push(lane(root, log, now));
        }
    }

    let recent: Vec<Touch> = touches
        .into_iter()
        .filter(|t| now.saturating_sub(t.time) < RECENT_MS)
        .collect();
    let collisions = team::collision_json(&team::collisions(&recent));

    lanes.sort_by_key(|(last, _)| std::cmp::Reverse(*last));
    let lanes: Vec<Value> = lanes.into_iter().map(|(_, lane)| lane).take(16).collect();
    let busy = lanes.iter().filter(|l| l["active"] == true).count();

    json!({
        "lanes": lanes,
        "overlap": busy >= 2,
        "collisions": collisions,
        "folders": roots.len(),
    })
}

fn lane(root: &Path, log: &Path, now: u64) -> (u64, Value) {
    let records = store::read(log).unwrap_or_default();

    let mut flags = Vec::new();
    let mut recent = Vec::new();
    for (i, record) in history::steps(&records).enumerate() {
        for flag in rules::check(record) {
            recent.push(json!({
                "step": i + 1,
                "level": format!("{:?}", flag.severity).to_lowercase(),
                "title": flag.title,
                "detail": flag.detail,
            }));
            flags.push(flag);
        }
    }
    let recent = {
        let mut recent = recent;
        recent.split_off(recent.len().saturating_sub(5))
    };

    let all = tasks::build(&records);
    let current = all.iter().rev().find(|t| !t.steps.is_empty());
    let points = score::score(&flags);
    let last = records.iter().filter_map(|r| r["time"].as_u64()).max().unwrap_or(0);

    let value = json!({
        "id": log.file_stem().unwrap_or_default().to_string_lossy(),
        "project": root.file_name().map(|n| n.to_string_lossy().to_string()),
        "agent": records.first().and_then(|r| r["event"]["agent"].as_str()).unwrap_or("unknown"),
        "steps": history::steps(&records).count(),
        "flags": flags.len(),
        "score": points,
        "grade": score::grade(points).to_string(),
        "task": current.map(|t| t.title()),
        "verified": current.map(|t| receipt::build(t, None).verified),
        "recent": recent,
        "active": now.saturating_sub(last) < ACTIVE_MS,
    });
    (last, value)
}

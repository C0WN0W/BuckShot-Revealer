use crate::state::Shared;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

const INDEX_HTML: &str = include_str!("../assets/index.html");
const MAX_HEADER: usize = 16 * 1024;

pub fn serve(shared: Arc<Shared>, addr: String) {
    let listener = match TcpListener::bind(&addr) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("[http ] bind {addr} failed: {e} (try another --http port)");
            return;
        }
    };
    println!("[http ] ui ready: http://{addr}/");
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let sh = Arc::clone(&shared);
                thread::spawn(move || {
                    let _ = handle(stream, sh);
                });
            }
            Err(_) => continue,
        }
    }
}

fn handle(mut stream: TcpStream, shared: Arc<Shared>) -> std::io::Result<()> {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));

    let mut raw = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        let n = stream.read(&mut buf)?;
        if n == 0 {
            return Ok(());
        }
        raw.extend_from_slice(&buf[..n]);
        if raw.windows(4).any(|w| w == b"\r\n\r\n") || raw.len() > MAX_HEADER {
            break;
        }
    }

    let head = String::from_utf8_lossy(&raw);
    let target = head
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or("/");
    let path = target.split('?').next().unwrap_or("/");

    match path {
        "/" | "/index.html" => respond(
            &mut stream,
            "200 OK",
            "text/html; charset=utf-8",
            INDEX_HTML.as_bytes(),
        ),
        "/api/state" => respond(
            &mut stream,
            "200 OK",
            "application/json; charset=utf-8",
            shared.snapshot_json().as_bytes(),
        ),
        "/api/health" => respond(&mut stream, "200 OK", "text/plain", b"ok"),
        "/events" => sse(&mut stream, shared),
        "/favicon.ico" => respond(&mut stream, "204 No Content", "text/plain", b""),
        _ => respond(
            &mut stream,
            "404 Not Found",
            "text/plain; charset=utf-8",
            "404 not found".as_bytes(),
        ),
    }
}

fn respond(stream: &mut TcpStream, status: &str, ctype: &str, body: &[u8]) -> std::io::Result<()> {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

fn sse(stream: &mut TcpStream, shared: Arc<Shared>) -> std::io::Result<()> {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(None);
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    stream.write_all(
        b"HTTP/1.1 200 OK\r\n\
          Content-Type: text/event-stream; charset=utf-8\r\n\
          Cache-Control: no-store\r\n\
          Connection: keep-alive\r\n\
          Transfer-Encoding: chunked\r\n\r\n",
    )?;
    stream.flush()?;

    write_chunk(stream, &format!("retry: 1000\ndata: {}\n\n", shared.snapshot_json()))?;

    let mut seen = shared.version();
    loop {
        let version = shared.wait_change(seen, Duration::from_secs(15));
        if version != seen {
            seen = version;
            let json = shared.snapshot_json();
            write_chunk(stream, &format!("data: {json}\n\n"))?;
        } else {
            write_chunk(stream, ": ping\n\n")?;
        }
    }
}

fn write_chunk(stream: &mut TcpStream, data: &str) -> std::io::Result<()> {
    write!(stream, "{:x}\r\n{}\r\n", data.len(), data)?;
    stream.flush()
}

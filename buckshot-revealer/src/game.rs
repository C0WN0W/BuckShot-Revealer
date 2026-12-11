use crate::json;
use crate::state::{key_for_port, source_ports, Link, Round, Shared, SOURCE_KEYS};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::thread::{self, sleep};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const PROBE_TIMEOUT: Duration = Duration::from_millis(250);
const RETRY_DELAY: Duration = Duration::from_millis(700);

pub fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

pub fn run(host: &str, ports: &[u16], shared: Arc<Shared>, quiet: bool) {
    for &port in ports {
        let sh = Arc::clone(&shared);
        let host = host.to_string();
        thread::spawn(move || run_one(&host, port, sh, quiet));
    }
    loop {
        sleep(Duration::from_secs(3600));
    }
}

pub fn default_ports() -> Vec<u16> {
    let mut ports = Vec::new();
    for key in SOURCE_KEYS {
        ports.extend_from_slice(source_ports(key));
    }
    ports
}

fn run_one(host: &str, port: u16, shared: Arc<Shared>, quiet: bool) {
    let key = key_for_port(port);
    let addr = match (host, port).to_socket_addrs().ok().and_then(|mut it| it.next()) {
        Some(a) => a,
        None => {
            shared.set_link(key, port, Link::Down, Some(format!("cannot resolve {host}")));
            return;
        }
    };

    let mut warned = false;
    loop {
        match TcpStream::connect_timeout(&addr, PROBE_TIMEOUT) {
            Ok(stream) => {
                let _ = stream.set_nodelay(true);
                shared.set_link(key, port, Link::Up, None);
                if !quiet {
                    println!(
                        "[link ] {key} connected {}:{}  (t+{:.1}s)",
                        addr.ip(),
                        port,
                        shared.elapsed_secs()
                    );
                }
                if let Ok(mut w) = stream.try_clone() {
                    let _ = w.write_all(b"{\"cmd\":\"seq\"}\n");
                    let _ = w.flush();
                }
                read_loop(stream, key, &shared, quiet);
                shared.set_link(key, port, Link::Down, Some("game closed the socket".to_string()));
                if !quiet {
                    println!("[link ] {key} closed (t+{:.1}s)", shared.elapsed_secs());
                }
                warned = false;
            }
            Err(_) => {
                shared.set_link(key, port, Link::Down, Some(format!("no listener on {host}:{port}")));
                if !quiet && !warned && !shared.any_up(key) {
                    println!("[link ] {key} waiting for game on {host}:{port}");
                    warned = true;
                }
            }
        }
        sleep(RETRY_DELAY);
    }
}

fn read_loop(stream: TcpStream, key: &'static str, shared: &Shared, quiet: bool) {
    let reader = BufReader::new(stream);
    for line in reader.lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        handle(line, key, shared, quiet);
    }
}

fn handle(line: &str, key: &'static str, shared: &Shared, quiet: bool) {
    let kind = json::str_field(line, "type").unwrap_or_default();
    match kind.as_str() {
        "shells" => {
            let seq = json::str_field(line, "seq").unwrap_or_default();
            let live = seq.chars().filter(|c| *c == '1').count();
            let blank = seq.chars().filter(|c| *c == '0').count();
            let round = shared.push_round(
                key,
                Round {
                    src: key.to_string(),
                    index: 0,
                    seq,
                    live,
                    blank,
                    recv_ms: now_ms(),
                    game_ts: json::int_field(line, "ts").unwrap_or(0),
                    approx: json::str_field(line, "approx")
                        .map(|v| v.trim() == "true")
                        .unwrap_or(false),
                    current: json::str_field(line, "current").unwrap_or_default(),
                    current_src: json::str_field(line, "current_src").unwrap_or_default(),
                    current_age_ms: json::int_field(line, "current_age_ms").unwrap_or(0),
                    last_shot: json::str_field(line, "last_shot").unwrap_or_default(),
                    round_index: json::int_field(line, "round_index").unwrap_or(-1),
                    sequence_index: json::int_field(line, "sequence_index").unwrap_or(-1),
                },
            );
            if !quiet {
                println!(
                    "[round] {:<2} #{:<3} {:<12} | live {} blank {} | first {} | t+{:.1}s",
                    round.src,
                    round.index,
                    if round.seq.is_empty() { "-" } else { &round.seq },
                    round.live,
                    round.blank,
                    round.first(),
                    shared.elapsed_secs()
                );
            }
        }
        "hello" => {
            if !quiet {
                let mode = json::str_field(line, "mode").unwrap_or_default();
                let port = json::int_field(line, "port").unwrap_or(0);
                println!("[link ] {key} says hello (mode {mode}, port {port})");
            }
        }
        "pong" => {}
        _ => {
            if !quiet {
                println!("[raw  ] {key} {line}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_ports_cover_all_sources() {
        let ports = default_ports();
        assert_eq!(ports, vec![29000, 29001, 29002, 29003, 29004, 29005]);
    }

    #[test]
    fn ports_map_to_sources() {
        assert_eq!(key_for_port(29000), "sp");
        assert_eq!(key_for_port(29001), "sp");
        assert_eq!(key_for_port(29002), "mp");
        assert_eq!(key_for_port(29003), "mp");
        assert_eq!(key_for_port(29004), "mpc");
        assert_eq!(key_for_port(29005), "mpc");
    }

    #[test]
    fn bits_counting() {
        let s = "1011";
        assert_eq!(s.chars().filter(|c| *c == '1').count(), 3);
        assert_eq!(s.chars().filter(|c| *c == '0').count(), 1);
    }
}

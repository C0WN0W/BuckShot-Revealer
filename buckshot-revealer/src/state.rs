use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex};

pub const HISTORY_LIMIT: usize = 200;
pub const SOURCE_KEYS: [&str; 3] = ["sp", "mp", "mpc"];

/// sp-SinglePlayer（ShellSpawner）/ mp-MultiPlayer host（MP_RoundManager host）
/// mpc-MultiPlayer client（弹序由房主通过 game packet 同步过来）
pub fn source_ports(key: &str) -> &'static [u16] {
    match key {
        "sp" => &[29000, 29001],
        "mp" => &[29002, 29003],
        "mpc" => &[29004, 29005],
        _ => &[],
    }
}

pub fn key_for_port(port: u16) -> &'static str {
    match port {
        29000 | 29001 => "sp",
        29002 | 29003 => "mp",
        29004 | 29005 => "mpc",
        _ => "raw",
    }
}

#[derive(Clone, Debug)]
pub struct Round {
    pub src: String,
    pub index: u64,
    pub seq: String,
    pub live: usize,
    pub blank: usize,
    pub recv_ms: u128,
    pub game_ts: i64,
    /// true when the source only had the public mix (sequence_visible), not the real firing order
    pub approx: bool,
    /// shell currently in the chamber ("live"/"blank"/"")
    pub current: String,
    /// where `current` came from: "order" (real array) or "packet" (game packet)
    pub current_src: String,
    pub current_age_ms: i64,
    pub last_shot: String,
    /// mp only: 
    pub round_index: i64,
    pub sequence_index: i64,
}

impl Round {
    pub fn first(&self) -> char {
        self.seq.chars().next().unwrap_or('-')
    }

    pub fn to_json(&self) -> String {
        format!(
            "{{\"src\":\"{}\",\"index\":{},\"seq\":\"{}\",\"live\":{},\"blank\":{},\"count\":{},\"first\":\"{}\",\"recv_ms\":{},\"game_ts\":{},\"approx\":{},\"current\":\"{}\",\"current_src\":\"{}\",\"current_age_ms\":{},\"last_shot\":\"{}\",\"round_index\":{},\"sequence_index\":{}}}",
            self.src,
            self.index,
            escape(&self.seq),
            self.live,
            self.blank,
            self.seq.chars().count(),
            self.first(),
            self.recv_ms,
            self.game_ts,
            self.approx,
            escape(&self.current),
            escape(&self.current_src),
            self.current_age_ms,
            escape(&self.last_shot),
            self.round_index,
            self.sequence_index
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    Up,
    Down,
}

#[derive(Clone, Debug)]
pub struct Source {
    pub key: String,
    pub port: u16,
    pub latest: Option<Round>,
    pub received: u64,
}

#[derive(Clone, Debug)]
pub struct State {
    pub sources: Vec<Source>,
    pub links: BTreeMap<u16, Link>,
    pub errors: BTreeMap<u16, Option<String>>,
    pub history: VecDeque<Round>,
    pub pushed: u64,
    pub version: u64,
}

impl Default for State {
    fn default() -> Self {
        let sources = SOURCE_KEYS
            .iter()
            .map(|k| Source {
                key: k.to_string(),
                port: 0,
                latest: None,
                received: 0,
            })
            .collect();
        Self {
            sources,
            links: BTreeMap::new(),
            errors: BTreeMap::new(),
            history: VecDeque::new(),
            pushed: 0,
            version: 0,
        }
    }
}

impl State {
    pub fn to_json(&self) -> String {
        let sources: Vec<String> = self.sources.iter().map(|s| self.source_json(s)).collect();
        let history: Vec<String> = self.history.iter().take(20).map(|r| r.to_json()).collect();
        format!(
            "{{\"version\":{},\"pushed\":{},\"sources\":[{}],\"history\":[{}]}}",
            self.version,
            self.pushed,
            sources.join(","),
            history.join(",")
        )
    }

    fn source_json(&self, s: &Source) -> String {
        let ports = source_ports(&s.key);
        let up_port = ports
            .iter()
            .copied()
            .find(|p| self.links.get(p) == Some(&Link::Up));
        let up = up_port.is_some();
        let port = if s.port != 0 { s.port } else { up_port.unwrap_or(0) };
        let mut errs: Vec<String> = Vec::new();
        for p in ports {
            if self.links.get(p) != Some(&Link::Up) {
                if let Some(Some(e)) = self.errors.get(p) {
                    errs.push(e.clone());
                }
            }
        }
        let error = if errs.is_empty() {
            "null".to_string()
        } else {
            format!("\"{}\"", escape(&errs.join(" | ")))
        };
        format!(
            "{{\"key\":\"{}\",\"port\":{},\"link\":\"{}\",\"received\":{},\"error\":{},\"latest\":{}}}",
            s.key,
            port,
            if up { "up" } else { "down" },
            s.received,
            error,
            match &s.latest {
                Some(r) => r.to_json(),
                None => "null".to_string(),
            }
        )
    }
}

pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

pub struct Shared {
    state: Mutex<State>,
    cv: Condvar,
    started_at: std::time::Instant,
}

impl Shared {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(State::default()),
            cv: Condvar::new(),
            started_at: std::time::Instant::now(),
        })
    }

    pub fn elapsed_secs(&self) -> f64 {
        self.started_at.elapsed().as_secs_f64()
    }

    pub fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 单个端口的连通状态；来源的 up/down 由它所有候选端口汇总得出。
    pub fn set_link(&self, key: &str, port: u16, link: Link, error: Option<String>) {
        {
            let mut s = self.lock();
            let prev_link = s.links.get(&port).copied();
            let prev_err = s.errors.get(&port).cloned().flatten();
            s.links.insert(port, link);
            s.errors.insert(port, error.clone());
            if link == Link::Up {
                if s.sources.iter().all(|x| x.key != key) {
                    s.sources.push(Source {
                        key: key.to_string(),
                        port,
                        latest: None,
                        received: 0,
                    });
                }
                if let Some(src) = s.sources.iter_mut().find(|x| x.key == key) {
                    src.port = port;
                }
            }
            if prev_link == Some(link) && prev_err == error {
                return;
            }
            s.version += 1;
        }
        self.cv.notify_all();
    }

    pub fn push_round(&self, key: &str, mut round: Round) -> Round {
        {
            let mut s = self.lock();
            if s.sources.iter().all(|x| x.key != key) {
                s.sources.push(Source {
                    key: key.to_string(),
                    port: 0,
                    latest: None,
                    received: 0,
                });
            }
            round.src = key.to_string();
            {
                let src = s
                    .sources
                    .iter_mut()
                    .find(|x| x.key == key)
                    .expect("source exists");
                src.received += 1;
                round.index = src.received;
                src.latest = Some(round.clone());
            }
            s.history.push_front(round.clone());
            while s.history.len() > HISTORY_LIMIT {
                s.history.pop_back();
            }
            s.pushed += 1;
            s.version += 1;
        }
        self.cv.notify_all();
        round
    }

    pub fn snapshot_json(&self) -> String {
        self.lock().to_json()
    }

    pub fn any_up(&self, key: &str) -> bool {
        let s = self.lock();
        source_ports(key)
            .iter()
            .any(|p| s.links.get(p) == Some(&Link::Up))
    }

    pub fn version(&self) -> u64 {
        self.lock().version
    }

    pub fn wait_change(&self, seen: u64, timeout: std::time::Duration) -> u64 {
        let mut guard = self.lock();
        if guard.version == seen {
            let (g, _) = self
                .cv
                .wait_timeout(guard, timeout)
                .unwrap_or_else(|e| e.into_inner());
            guard = g;
        }
        guard.version
    }
}

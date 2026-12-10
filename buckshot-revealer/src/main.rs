//! BuckShot Revealer
//!
//! Data flows:
//!   Godot ShellSpawner.gd  --TCP 29000/29001-->  sp (Full sequence)
//!   Godot MP_RoundManager.gd --TCP 29002/29003--> mp (Remaining sequence)
//!                                             └─ Revealer --SSE--> Browser
//!
//! Usage:
//!   buckshot-revealer                                         | connect to 127.0.0.1:29000~29003 in default, UI renders on http://127.0.0.1:29100
//!   buckshot-revealer --game-port 29002                       | connect to this port only
//!   buckshot-revealer --http 127.0.0.1:8080                   |
//!   buckshot-revealer --quiet                                 | no log

mod game;
mod http;
mod json;
mod state;

use std::env;
use std::process;
use std::sync::Arc;
use std::thread;

fn usage() {
    eprintln!(
        "BuckShot Revealer 0.2.0\n\n\
         \x20 --game-host <HOST>   game TCP host (default 127.0.0.1)\n\
         \x20 --game-port <PORT>   pin one game port (default probe 29000-29003)\n\
         \x20 --http <ADDR:PORT>   ui listen addr (default 127.0.0.1:29100)\n\
         \x20 -q, --quiet          no console log\n\
         \x20 -h, --help           show this help"
    );
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut game_host = String::from("127.0.0.1");
    //default: 29000/29001 sp，29002/29003 mp
    let mut game_ports: Vec<u16> = game::default_ports();
    let mut http_addr = String::from("127.0.0.1:29100");
    let mut quiet = false;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--game-host" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    game_host = v.clone();
                }
            }
            "--game-port" => {
                i += 1;
                match args.get(i).and_then(|v| v.parse::<u16>().ok()) {
                    Some(p) => game_ports = vec![p],
                    None => {
                        eprintln!("--game-port needs a port num!");
                        process::exit(2);
                    }
                }
            }
            "--http" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    http_addr = v.clone();
                }
            }
            "--quiet" | "-q" => quiet = true,
            "--help" | "-h" => {
                usage();
                return;
            }
            other => {
                eprintln!("Unknown arg: {other}");
                usage();
                process::exit(2);
            }
        }
        i += 1;
    }

    let shared = state::Shared::new();

    {
        let sh = Arc::clone(&shared);
        let addr = http_addr.clone();
        thread::spawn(move || http::serve(sh, addr));
    }

    if !quiet {
        println!(
            "BuckShot Revealer: game {}:{:?}  ->  ui http://{}/",
            game_host,
            game_ports,
            http_addr
        );
        println!("                   Ctrl+C to quit");
    }

    game::run(&game_host, &game_ports, shared, quiet);
}

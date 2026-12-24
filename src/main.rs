#![cfg_attr(windows, windows_subsystem = "windows")]

use sift::engine::{Effort, Engine};
use sift::filter::Filter;
use std::time::Duration;

fn main() -> eframe::Result {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let seconds = words.get(1).and_then(|v| v.parse().ok()).unwrap_or(10.0);
    match words.first().map(String::as_str) {
        Some("bench") => bench(seconds),
        Some("find") => find(seconds),
        Some(_) => println!("sift                 open the window\nsift find [seconds]  print seeds for the default filter\nsift bench [seconds] measure speed at each effort level"),
        None => return sift::ui::open(),
    }
    Ok(())
}

fn find(seconds: f64) {
    let mut engine = Engine::start(Filter::default(), Effort::Medium, Vec::new());
    std::thread::sleep(Duration::from_secs_f64(seconds));
    engine.stop();
    engine.shared.best().iter().for_each(|hit| println!("{}", hit.line()));
}

fn bench(seconds: f64) {
    for effort in [Effort::Low, Effort::Medium, Effort::High] {
        let mut engine = Engine::start(Filter::default(), effort, Vec::new());
        std::thread::sleep(Duration::from_secs_f64(seconds));
        let shared = engine.shared.clone();
        let tally = shared.tally();
        let (tested, covered) = (tally.tested as f64 / seconds, tally.covered as f64 / seconds);
        engine.stop();
        let best = shared.best();
        println!(
            "{effort:?}: {} threads, {:.0}M structure seeds tested/s, {:.0}M covered/s, {:.1} trillion world seeds/s, {} matches, best score {}, worst kept {}",
            effort.threads(),
            tested / 1e6,
            covered / 1e6,
            covered * 65536.0 / 1e12,
            tally.found,
            best.first().map_or(0, |h| h.score),
            best.last().map_or(0, |h| h.score)
        );
    }
}

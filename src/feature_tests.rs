use crate::engine::Effort;
use crate::estimate::{Estimate, History, Key, Odds, Sample};
use crate::filter::{Filter, Rule, Start};
use std::time::Duration;

fn sample(seconds: u64, portal: u64) -> Sample {
    Sample::new(Duration::from_secs(seconds), [0, portal, 0, 0, 0])
}

fn key() -> Key {
    Key::new(&Filter { starts: [false, true, false, false, false], ..Default::default() }, Effort::Medium)
}

#[test]
fn stored_searches_are_weighted_by_elapsed_time_and_restored() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("saved.json");
    let mut history = History::default();
    history.record_at(&file, key(), sample(10, 10)).unwrap();
    history.record_at(&file, key(), sample(90, 30)).unwrap();
    let restored = History::load(&file);
    let estimate = Estimate::make(restored.get(&key()), None).unwrap();
    assert_eq!(estimate.per_second, 0.4);
    assert!(!estimate.upper);
    assert_eq!(estimate.lines(), ("~0.4/s   ~24/min   ~1,440/hour".into(), "About 2.5s per match".into()));
}

#[test]
fn concurrent_app_instances_keep_each_others_searches() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("saved.json");
    let ready = std::sync::Barrier::new(8);
    std::thread::scope(|threads| {
        for _ in 0..8 {
            threads.spawn(|| {
                let mut instance = History::load(&file);
                ready.wait();
                instance.record_at(&file, key(), sample(10, 3)).unwrap();
            });
        }
    });
    let restored = History::load(&file).get(&key());
    assert_eq!(restored.count(), 24);
    assert_eq!(Estimate::make(restored, None).unwrap().per_second, 0.3);
}

#[test]
fn stricter_loot_scales_the_baseline_and_real_results_take_over() {
    let base = sample(10, 100);
    let odds = [Odds::Certain, Odds::Measured(0.000_1), Odds::Certain, Odds::Certain, Odds::Certain];
    let predicted = Estimate::make(Sample::default(), Some((base, odds))).unwrap();
    assert_eq!(predicted.per_second, 0.001);
    assert_eq!(predicted.lines().1, "About 16.7m per match");
    let observed = Estimate::make(sample(100, 20), Some((base, odds))).unwrap();
    assert_eq!(observed.per_second, 0.2);
}

#[test]
fn zero_loot_samples_do_not_turn_into_an_exact_eta_or_impossibility() {
    let odds = [Odds::Certain, Odds::Upper(0.000_1), Odds::Certain, Odds::Certain, Odds::Certain];
    let estimate = Estimate::make(Sample::default(), Some((sample(10, 100), odds))).unwrap();
    assert!(estimate.upper);
    assert!(estimate.lines().0.starts_with("<0.001/s"));
    assert_eq!(Estimate::make(sample(10, 0), None).unwrap().lines().1, "No reliable ETA yet");
    assert!(Estimate::make(Sample::default(), None).is_none());
}

#[test]
fn history_keys_distinguish_effort_and_filters_but_ignore_rule_order_and_disabled_starts() {
    let a = Rule { start: Start::Portal, item: 1, enchant: None, count: 2 };
    let b = Rule { item: 2, ..a.clone() };
    let unused = Rule { start: Start::Village, ..a.clone() };
    let mut filter = Filter { starts: [false, true, false, false, false], rules: vec![a.clone(), b.clone()], ..Default::default() };
    let initial = Key::new(&filter, Effort::Medium);
    filter.rules = vec![b, unused, a];
    assert_eq!(Key::new(&filter, Effort::Medium), initial);
    assert_ne!(Key::new(&filter, Effort::Low), initial);
    filter.fortress_distance -= 8;
    assert_ne!(Key::new(&filter, Effort::Medium), initial);
}

#[test]
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn updater_framework_is_resolved_only_from_the_owning_app_bundle() {
    use crate::updates::framework_path;
    use std::path::{Path, PathBuf};
    assert_eq!(
        framework_path(Path::new("/Applications/Renamed Sift.app/Contents/MacOS/sift")),
        Some(PathBuf::from("/Applications/Renamed Sift.app/Contents/Frameworks/Sparkle.framework/Sparkle"))
    );
    assert_eq!(framework_path(Path::new("/tmp/target/debug/sift")), None);
    assert_eq!(framework_path(Path::new("/tmp/NotAnApp/Contents/MacOS/sift")), None);
}

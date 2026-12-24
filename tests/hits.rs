use sift::biome::{BASALT_DELTAS, BIOMES, NO_VILLAGE, ShipKind};
use sift::filter::{Filter, Hit, LootOdds, NETHER, Rule, Start};
use sift::loot::{BOOK, Haul};
use sift::portal;
use sift::chests::{temple, treasure};
use sift::nether::NetherBiomes;
use sift::layers::Rect;
use sift::rng::{MASK, Rng, step};
use sift::search::{Shared, Worker, patch};
use sift::spawn::{AREA, SpawnPicks};
use std::time::{Duration, Instant};

fn gap(a: (i32, i32), b: (i32, i32)) -> i32 {
    (((a.0 - b.0).pow(2) + (a.1 - b.1).pow(2)) as f32).sqrt() as i32
}

fn confirm(filter: &Filter, hit: &Hit) {
    let world = hit.seed as u64;
    let low = world & MASK;
    let chunk = SpawnPicks::new(low).chunk(&patch(world, AREA)).unwrap();
    assert_eq!((hit.spawn.0 >> 4, hit.spawn.1 >> 4), chunk, "{hit:?}");
    assert_eq!(hit.start_distance, gap(hit.spawn, hit.start_at));
    assert!(hit.start_distance <= filter.start_distance && filter.starts[hit.start as usize]);
    let (cx, cz) = (hit.start_at.0 >> 4, hit.start_at.1 >> 4);
    let there = match hit.start.grid() {
        Some(grid) => {
            let (x, z, _) = grid.chunk(low, cx.div_euclid(grid.spacing), cz.div_euclid(grid.spacing));
            (x, z) == (cx, cz)
        }
        None => Rng::region(low, cx, cz, 10387320).float() < 0.01,
    };
    assert!(there, "{hit:?}");
    let biome = &BIOMES[patch(world, Rect::new(cx * 4 + 2, cz * 4 + 2, 1, 1))[0] as usize];
    assert!(match hit.start {
        Start::Village => biome.village != NO_VILLAGE,
        Start::Portal => true,
        Start::Shipwreck => biome.ship != ShipKind::None,
        Start::Temple => biome.temple,
        Start::Treasure => biome.treasure,
    });
    let haul: Option<Haul> = match hit.start {
        Start::Portal => Some(portal::loot(low, cx, cz)),
        Start::Temple => Some(temple(low, cx, cz)),
        Start::Treasure => Some(treasure(low, cx, cz)),
        _ => None,
    };
    if let Some(haul) = haul {
        assert!(filter.accepts(hit.start, &haul), "{hit:?}");
        assert!(haul.contents().iter().all(|line| hit.chest.contains(line)), "{hit:?}");
    }
    for rule in filter.rules_for(hit.start) {
        assert!(hit.loot.contains(&BOOK.item_label(rule.item).to_lowercase()), "{hit:?}");
    }
    let entry = (hit.start_at.0 >> 3, hit.start_at.1 >> 3);
    let nether = NetherBiomes::new(low);
    if filter.no_deltas {
        assert_ne!(nether.at(entry.0 >> 2, entry.1 >> 2), BASALT_DELTAS);
    }
    let complex = |x: i32, z: i32| {
        let (gx, gz, state) = NETHER.chunk(low, (x >> 4).div_euclid(27), (z >> 4).div_euclid(27));
        assert_eq!((gx, gz), (x >> 4, z >> 4));
        (step(state) >> 17) % 5 >= 2
    };
    assert_eq!(hit.bastion.is_some(), filter.bastion_distance > 0);
    if let Some((kind, x, z, distance)) = hit.bastion {
        assert!(complex(x, z) && distance == gap(entry, (x, z)) && distance <= filter.bastion_distance);
        assert!(filter.bastions[kind as usize] && Rng::structure(low, x >> 4, z >> 4).int(4) as u8 == kind);
        assert_ne!(nether.at_chunk(x >> 4, z >> 4), BASALT_DELTAS);
    }
    assert_eq!(hit.fortress.is_some(), filter.fortress_distance > 0);
    if let Some((x, z, distance)) = hit.fortress {
        assert!(!complex(x, z) && distance == gap(entry, (x, z)) && distance <= filter.fortress_distance);
    }
}

fn hunt(filter: Filter, least: usize) {
    let shared = Shared::new(filter.clone());
    let mut worker = Worker::new(&shared, 2024);
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(20) && shared.best().len() < least {
        worker.unit();
    }
    let best = shared.best();
    assert!(best.len() >= least, "only {} for {filter:?}", best.len());
    best.iter().for_each(|hit| confirm(&filter, hit));
}

#[test]
fn default_filter_hits_check_out() {
    hunt(Filter::default(), 150);
}

#[test]
fn each_start_works_without_nether_filters() {
    for start in Start::ALL {
        let mut filter = Filter { starts: [false; 5], bastion_distance: 0, fortress_distance: 0, no_deltas: false, ..Filter::default() };
        filter.starts[start as usize] = true;
        hunt(filter, 10);
    }
}

#[test]
fn tight_filter_hits_check_out() {
    hunt(Filter { start_distance: 48, bastion_distance: 48, bastions: [false, false, true, false], fortress_distance: 64, ..Filter::default() }, 25);
}

#[test]
fn loose_filter_hits_check_out() {
    hunt(Filter { start_distance: 256, smith: false, portal_ready: false, iron: 0, bastion_distance: 400, fortress_distance: 400, no_deltas: false, ..Filter::default() }, 150);
}

#[test]
fn single_nether_target_works() {
    hunt(Filter { bastion_distance: 0, fortress_distance: 80, ..Filter::default() }, 40);
    hunt(Filter { bastion_distance: 80, fortress_distance: 0, ..Filter::default() }, 40);
}

fn rule(start: Start, item: &str, enchant: Option<(&str, u8)>, count: i32) -> Rule {
    let choice = BOOK.choices(start).into_iter().find(|c| BOOK.items[c.item as usize] == item).unwrap();
    let enchant = enchant.map(|(name, level)| {
        let found = choice.enchants.iter().find(|e| BOOK.enchants[e.0 as usize] == name).unwrap();
        assert!(level <= found.1);
        (found.0, level)
    });
    Rule { start, item: choice.item, enchant, count }
}

fn only(start: Start, rules: Vec<Rule>) -> Filter {
    let mut filter = Filter { starts: [false; 5], rules, ..Filter::default() };
    filter.starts[start as usize] = true;
    filter
}

#[test]
fn looting_three_portals_turn_up() {
    hunt(only(Start::Portal, vec![rule(Start::Portal, "golden_sword", Some(("looting", 3)), 1)]), 3);
}

#[test]
fn other_chest_rules_turn_up() {
    hunt(only(Start::Village, vec![rule(Start::Village, "obsidian", None, 5), rule(Start::Village, "iron_sword", None, 1)]), 2);
    hunt(only(Start::Shipwreck, vec![rule(Start::Shipwreck, "leather_boots", Some(("depth_strider", 2)), 1)]), 3);
    hunt(only(Start::Temple, vec![rule(Start::Temple, "enchanted_book", Some(("looting", 3)), 1)]), 1);
    hunt(only(Start::Treasure, vec![rule(Start::Treasure, "diamond", None, 4), rule(Start::Treasure, "tnt", None, 1)]), 5);
}

#[test]
fn enchanted_loot_is_as_rare_as_the_tables_say() {
    let filter = only(Start::Portal, vec![rule(Start::Portal, "golden_sword", Some(("looting", 3)), 1)]);
    let each = 15.0 / 398.0 / 30.0;
    let exact = (4..=8).map(|n| 1.0 - (1.0f64 - each).powi(n)).sum::<f64>() / 5.0;
    let LootOdds::About(count) = filter.loot_odds(Start::Portal, Duration::from_secs(5)) else { panic!("too rare") };
    assert!((count as f64 * exact - 1.0).abs() < 0.2, "{count} {exact}");
    let hopeless = only(Start::Portal, vec![rule(Start::Portal, "enchanted_golden_apple", None, 8)]);
    assert!(matches!(hopeless.loot_odds(Start::Portal, Duration::from_millis(50)), LootOdds::RarerThan(_)));
}

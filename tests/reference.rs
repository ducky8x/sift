use sift::biome::{BASALT_DELTAS, BIOMES, NO_VILLAGE, PortalKind, ShipKind};
use sift::chests::Ship;
use sift::filter::{NETHER, Start};
use sift::layers::{Rect, Scratch, Sisters};
use sift::loot::{BOOK, Haul, TABLES};
use sift::nether::NetherBiomes;
use sift::portal::Portal;
use sift::rng::{MASK, Rng, step};
use sift::search::patch;
use sift::spawn::{AREA, SpawnPicks};
use sift::terrain::{Ground, Terrain};
use sift::village::Village;
use std::collections::BTreeMap;

fn lines(name: &str) -> Option<Vec<String>> {
    let path = format!("{}/tests/reference/{name}.txt", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path).ok().map(|t| t.lines().map(str::to_string).collect())
}

fn numbers(line: &str) -> Vec<i64> {
    line.split(' ').map(|v| v.parse().unwrap()).collect()
}

#[test]
fn overworld_biomes_match_the_game() {
    let mut by_seed: BTreeMap<i64, Vec<(i32, i32, u8)>> = BTreeMap::new();
    for line in lines("biome").unwrap() {
        let v = numbers(&line);
        by_seed.entry(v[0]).or_default().push((v[1] as i32, v[2] as i32, v[3] as u8));
    }
    let mut wrong = Vec::new();
    let mut total = 0;
    for (seed, points) in by_seed {
        let seed = seed as u64;
        let mut scratch = Scratch::default();
        for (x, z, want) in points {
            let sisters = Sisters::new(seed & sift::rng::MASK, &[Rect::new(x, z, 1, 1)]);
            sisters.begin(seed >> 48, &mut scratch);
            sisters.full(0, seed >> 48, &mut scratch);
            total += 1;
            if scratch.out[0] != want {
                wrong.push((seed as i64, x, z, want, scratch.out[0]));
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {total} wrong, first {:?}", wrong.len(), &wrong[..wrong.len().min(8)]);
}

#[test]
fn nether_biomes_match_the_game() {
    let mut wrong = 0;
    let mut last = None;
    for line in lines("nether").unwrap() {
        let v = numbers(&line);
        if last.as_ref().map(|(s, _)| *s) != Some(v[0]) {
            last = Some((v[0], NetherBiomes::new(v[0] as u64)));
        }
        if last.as_ref().unwrap().1.at(v[1] as i32, v[2] as i32) != v[3] as u8 {
            wrong += 1;
        }
    }
    assert_eq!(wrong, 0);
}

#[test]
fn spawn_chunks_match_the_game() {
    let mut scratch = Scratch::default();
    let mut wrong = 0;
    for line in lines("spawn").unwrap() {
        let v = numbers(&line);
        let seed = v[0] as u64;
        let sisters = Sisters::new(seed & MASK, &[AREA]);
        sisters.begin(seed >> 48, &mut scratch);
        sisters.land(0, seed >> 48, &mut scratch);
        let chunk = SpawnPicks::new(seed).chunk(&scratch.out).unwrap_or((0, 0));
        if chunk != (v[1] as i32 >> 4, v[2] as i32 >> 4) {
            wrong += 1;
        }
    }
    assert_eq!(wrong, 0);
}

#[test]
fn terrain_heights_match_the_game() {
    let mut wrong = 0;
    let mut last: Option<(u64, Terrain)> = None;
    for line in lines("height").unwrap() {
        let v = numbers(&line);
        let seed = v[0] as u64;
        if last.as_ref().map(|l| l.0) != Some(seed) {
            last = Some((seed, Terrain::new(seed)));
        }
        let (x, z) = (v[1] as i32, v[2] as i32);
        let rect = Rect::new((x >> 2) - 3, (z >> 2) - 3, 8, 8);
        let biomes = patch(seed, rect);
        let mut ground = Ground::new(&last.as_ref().unwrap().1, &biomes, rect);
        if (ground.surface(x, z), ground.floor(x, z)) != (v[3] as i32, v[4] as i32) {
            wrong += 1;
        }
    }
    assert_eq!(wrong, 0);
}

#[test]
fn loot_matches_the_game() {
    let mut wrong = Vec::new();
    for line in lines("loot").unwrap() {
        let (items, gear) = line.split_once(" |").unwrap();
        let f: Vec<&str> = items.split(' ').collect();
        let table = TABLES.iter().find(|t| t.0 == f[0]).unwrap().1;
        let mut haul = Haul::default();
        haul.add(table, f[1].parse().unwrap());
        let mut got: Vec<String> = haul.items.iter().enumerate().filter(|(_, n)| **n > 0).map(|(i, n)| format!("{}:{n}", BOOK.items[i])).collect();
        got.sort_by(|a, b| a.split(':').next().cmp(&b.split(':').next()));
        let mut worn = std::collections::BTreeMap::new();
        for g in haul.gear() {
            *worn.entry(format!("{}@{}@{}", BOOK.items[g.item as usize], BOOK.enchants[g.enchant as usize], g.level)).or_insert(0) += 1;
        }
        let worn: String = worn.iter().map(|(name, count)| format!(" {name}:{count}")).collect();
        if got.join(" ") != f[2..].join(" ") || worn != gear {
            wrong.push((line.clone(), got.join(" ")));
        }
    }
    assert!(wrong.is_empty(), "{} wrong, first {:?}", wrong.len(), wrong[0]);
}

const TURNS: [&str; 4] = ["NONE", "CLOCKWISE_90", "CLOCKWISE_180", "COUNTERCLOCKWISE_90"];

fn compare(kind: &str) -> (usize, Vec<String>) {
    let all = lines("struct").unwrap();
    let mut wrong = Vec::new();
    let mut total = 0;
    let mut seed = 0u64;
    let mut terrain = Terrain::new(0);
    let mut i = 0;
    while i < all.len() {
        let f: Vec<&str> = all[i].split(' ').collect();
        i += 1;
        if f[0] == "SEED" {
            seed = f[1].parse::<i64>().unwrap() as u64;
            if kind == "V" || kind == "R" {
                terrain = Terrain::new(seed);
            }
            continue;
        }
        let (cx, cz) = if f.len() > 2 { (f[1].parse::<i32>().unwrap(), f[2].parse::<i32>().unwrap()) } else { (0, 0) };
        let count = if f[0] == "V" { f[3].parse::<usize>().unwrap() } else { 0 };
        let body = &all[i..i + count];
        i += count;
        if f[0] != kind {
            continue;
        }
        total += 1;
        let rect = Rect::new(cx * 4 - 32, cz * 4 - 32, 68, 68);
        let biome = &BIOMES[patch(seed, Rect::new(cx * 4 + 2, cz * 4 + 2, 1, 1))[0] as usize];
        match kind {
            "V" => {
                let biomes = patch(seed, rect);
                let mut ground = Ground::new(&terrain, &biomes, rect);
                let village = Village::new(seed, cx, cz, biome.village, &mut ground).unwrap();
                let got: Vec<String> = (0..village.pieces.len())
                    .map(|p| {
                        let piece = &village.pieces[p];
                        format!("v {} {} {} {} {}", village.name(p), piece.at.0, piece.at.1, piece.at.2, TURNS[piece.rotation as usize])
                    })
                    .collect();
                if got != body {
                    let first = got.iter().zip(body).position(|(a, b)| a != b).unwrap_or(got.len().min(body.len()));
                    wrong.push(format!("{} at {cx} {cz}: {} vs {} pieces, differs at {first}: {:?} vs {:?}", seed as i64, got.len(), body.len(), got.get(first), body.get(first)));
                }
            }
            "R" => {
                let biomes = patch(seed, rect);
                let mut ground = Ground::new(&terrain, &biomes, rect);
                let portal = Portal::new(seed, cx, cz, biome.portal);
                let got = format!(
                    "R {cx} {cz} {} {} {} {} {}",
                    portal.template.name,
                    TURNS[portal.rotation as usize],
                    if portal.mirror { "FRONT_BACK" } else { "NONE" },
                    portal.height(&mut ground),
                    portal.placement.id()
                );
                if got != all[i - 1] {
                    wrong.push(format!("{}: {got} vs {}", seed as i64, all[i - 1]));
                }
            }
            _ => {
                let ship = Ship::new(seed, cx, cz, biome.ship == ShipKind::Beached);
                let got = format!("W {cx} {cz} {} {} {}", ship.template.name, TURNS[ship.rotation as usize], biome.ship == ShipKind::Beached);
                if got != all[i - 1] {
                    wrong.push(format!("{}: {got} vs {}", seed as i64, all[i - 1]));
                }
            }
        }
    }
    (total, wrong)
}

fn check(kind: &str) {
    let (total, wrong) = compare(kind);
    assert!(total > 0 && wrong.is_empty(), "{} of {total} wrong, first {:#?}", wrong.len(), &wrong[..wrong.len().min(4)]);
}

#[test]
fn village_layouts_match_the_game() {
    check("V");
}

#[test]
fn ruined_portals_match_the_game() {
    check("R");
}

#[test]
fn shipwrecks_match_the_game() {
    check("W");
}

#[test]
fn structure_positions_match_the_game() {
    let all = lines("struct").unwrap();
    let mut seed = 0u64;
    let mut expected: BTreeMap<u64, Vec<String>> = BTreeMap::new();
    for line in &all {
        let f: Vec<&str> = line.split(' ').collect();
        match f[0] {
            "SEED" => seed = f[1].parse::<i64>().unwrap() as u64,
            "V" | "R" | "W" | "D" | "U" | "F" => expected.entry(seed).or_default().push(format!("{} {} {}", f[0], f[1], f[2])),
            "Q" => {
                let kind = f[3].split('/').nth(1).unwrap();
                expected.entry(seed).or_default().push(format!("Q {} {} {kind}", f[1], f[2]));
            }
            _ => {}
        }
    }
    let mut wrong = Vec::new();
    for (seed, mut want) in expected {
        let mut got = Vec::new();
        let biome = |x: i32, z: i32| &BIOMES[patch(seed, Rect::new(x * 4 + 2, z * 4 + 2, 1, 1))[0] as usize];
        let nether = NetherBiomes::new(seed);
        for rx in -2..2 {
            for rz in -2..2 {
                for start in Start::ALL {
                    let Some(grid) = start.grid() else { continue };
                    let (x, z, _) = grid.chunk(seed, rx, rz);
                    let b = biome(x, z);
                    let (letter, there) = match start {
                        Start::Village => ("V", b.village != NO_VILLAGE),
                        Start::Portal => ("R", b.portal != PortalKind::None),
                        Start::Shipwreck => ("W", b.ship != ShipKind::None),
                        _ => ("D", b.temple),
                    };
                    if there {
                        got.push(format!("{letter} {x} {z}"));
                    }
                }
                let (x, z, state) = NETHER.chunk(seed, rx, rz);
                if (step(state) >> 17) as u32 % 5 < 2 {
                    got.push(format!("F {x} {z}"));
                } else if nether.at_chunk(x, z) != BASALT_DELTAS {
                    let kind = ["units", "hoglin_stable", "treasure", "bridge"][Rng::structure(seed, x, z).int(4) as usize];
                    got.push(format!("Q {x} {z} {kind}"));
                }
            }
        }
        for x in -40..40 {
            for z in -40..40 {
                if Rng::region(seed, x, z, 10387320).float() < 0.01 && biome(x, z).treasure {
                    got.push(format!("U {x} {z}"));
                }
            }
        }
        got.sort();
        want.sort();
        if got != want {
            let extra: Vec<_> = got.iter().filter(|g| !want.contains(g)).take(3).cloned().collect();
            let lost: Vec<_> = want.iter().filter(|w| !got.contains(w)).take(3).cloned().collect();
            wrong.push((seed as i64, extra, lost));
        }
    }
    assert!(wrong.is_empty(), "{} seeds wrong, first {:?}", wrong.len(), &wrong[..wrong.len().min(4)]);
}

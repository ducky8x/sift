use crate::loot::{Haul, Table};
use crate::rng::Rng;
use crate::template::{Names, Template, parse, turn};
use std::sync::LazyLock;

const BEACHED: usize = 11;
const PIVOT: (i32, i32) = (4, 15);

static SHIPS: LazyLock<Vec<Template>> = LazyLock::new(|| parse(include_str!("../data/ships.txt"), &mut Names::new(), &mut Names::new()));

pub struct Ship {
    pub template: &'static Template,
    pub rotation: u8,
    beached: bool,
    chunk: (i32, i32),
}

impl Ship {
    pub fn new(seed: u64, cx: i32, cz: i32, beached: bool) -> Self {
        let mut rng = Rng::structure(seed, cx, cz);
        let rotation = rng.int(4) as u8;
        let list = if beached { &SHIPS[..BEACHED] } else { &SHIPS[BEACHED..] };
        Ship { template: &list[rng.int(list.len() as i32) as usize], rotation, beached, chunk: (cx, cz) }
    }

    pub fn loot(&self, seed: u64) -> Haul {
        let place = |p| {
            let at = turn(p, self.rotation, false, PIVOT);
            ((at.0 >> 4) + self.chunk.0, (at.2 >> 4) + self.chunk.1)
        };
        let chests: Vec<(i32, i32)> = self.template.chests.iter().map(|c| place(c.0)).collect();
        let mut haul = Haul::default();
        let mut done: Vec<(i32, i32)> = Vec::new();
        for chunk in &chests {
            if done.contains(chunk) {
                continue;
            }
            done.push(*chunk);
            let mut rng = Rng::feature(seed, chunk.0, chunk.1, 40006);
            if self.beached {
                rng.int(3);
            }
            chests.iter().filter(|c| *c == chunk).for_each(|_| rng.skip(2));
            for (at, kind) in &self.template.markers {
                if place(*at) != *chunk {
                    continue;
                }
                let roll = rng.long();
                match kind.as_str() {
                    "treasure_chest" => haul.add(Table::ShipTreasure, roll),
                    "supply_chest" => haul.add(Table::ShipSupply, roll),
                    _ => {}
                }
            }
        }
        haul
    }
}

pub fn treasure(seed: u64, cx: i32, cz: i32) -> Haul {
    let mut haul = Haul::default();
    haul.add(Table::Treasure, Rng::feature(seed, cx, cz, 30001).long());
    haul
}

pub fn temple(seed: u64, cx: i32, cz: i32) -> Haul {
    let mut haul = Haul::default();
    let mut rng = Rng::feature(seed, cx, cz, 40003);
    for _ in 0..4 {
        haul.add(Table::Temple, rng.long());
    }
    haul
}

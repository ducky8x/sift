use crate::filter::Start;
use crate::rng::Rng;
use std::sync::LazyLock;

pub enum Extra {
    One,
    Count(i32, i32),
    Enchant(Vec<(u8, u8)>),
    Stew,
}

struct Entry {
    item: usize,
    weight: i32,
    extra: Extra,
}

struct Pool {
    low: i32,
    high: i32,
    total: i32,
    entries: Vec<Entry>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Table {
    Treasure = 0,
    ShipSupply = 1,
    ShipTreasure = 2,
    Portal = 3,
    Temple = 4,
    Smith = 5,
}

pub const TABLES: [(&str, Table); 6] = [
    ("buried_treasure", Table::Treasure),
    ("shipwreck_supply", Table::ShipSupply),
    ("shipwreck_treasure", Table::ShipTreasure),
    ("ruined_portal", Table::Portal),
    ("desert_pyramid", Table::Temple),
    ("village/village_weaponsmith", Table::Smith),
];

pub struct Book {
    pub items: Vec<String>,
    pub enchants: Vec<String>,
    tables: Vec<Vec<Pool>>,
}

pub struct Choice {
    pub item: u8,
    pub most: i32,
    pub enchants: Vec<(u8, u8)>,
}

fn tables_of(start: Start) -> (&'static [Table], i32) {
    match start {
        Start::Village => (&[Table::Smith], 1),
        Start::Portal => (&[Table::Portal], 1),
        Start::Shipwreck => (&[Table::ShipSupply, Table::ShipTreasure], 1),
        Start::Temple => (&[Table::Temple], 4),
        Start::Treasure => (&[Table::Treasure], 1),
    }
}

impl Book {
    pub fn choices(&self, start: Start) -> Vec<Choice> {
        let (tables, chests) = tables_of(start);
        let mut all: Vec<Choice> = Vec::new();
        for pool in tables.iter().flat_map(|t| &self.tables[*t as usize]) {
            for entry in pool.entries.iter().filter(|e| e.item != 0) {
                let (each, enchants) = match &entry.extra {
                    Extra::Count(_, high) => (*high, Vec::new()),
                    Extra::Enchant(list) => (1, list.clone()),
                    _ => (1, Vec::new()),
                };
                let most = pool.high * each * chests;
                match all.iter_mut().find(|c| c.item as usize == entry.item) {
                    Some(choice) => choice.most += most,
                    None => all.push(Choice { item: entry.item as u8, most, enchants }),
                }
            }
        }
        all.sort_by(|a, b| self.items[a.item as usize].cmp(&self.items[b.item as usize]));
        all
    }

    pub fn item_label(&self, item: u8) -> String {
        sentence(&self.items[item as usize])
    }

    pub fn enchant_label(&self, enchant: u8) -> String {
        match self.enchants[enchant as usize].as_str() {
            "sweeping" => "Sweeping Edge".into(),
            "vanishing_curse" => "Curse of Vanishing".into(),
            "binding_curse" => "Curse of Binding".into(),
            name => name.split('_').map(|w| if w == "of" { w.to_string() } else { sentence(w) }).collect::<Vec<_>>().join(" "),
        }
    }

    pub fn top_level(&self, enchant: u8) -> u8 {
        self.tables.iter().flatten().flat_map(|p| &p.entries).find_map(|e| match &e.extra {
            Extra::Enchant(list) => list.iter().find(|l| l.0 == enchant).map(|l| l.1),
            _ => None,
        }).unwrap_or(1)
    }

    pub fn magic_label(&self, enchant: u8, level: u8) -> String {
        let name = self.enchant_label(enchant);
        if self.top_level(enchant) == 1 { name } else { format!("{name} {}", ROMAN[level as usize]) }
    }
}

pub const ROMAN: [&str; 6] = ["", "I", "II", "III", "IV", "V"];

fn sentence(name: &str) -> String {
    let spaced = name.replace('_', " ");
    spaced[..1].to_uppercase() + &spaced[1..]
}

pub static BOOK: LazyLock<Book> = LazyLock::new(|| {
    let mut items: Vec<String> = FIXED.iter().map(|s| s.to_string()).collect();
    let mut enchants: Vec<String> = Vec::new();
    let mut tables: Vec<Vec<Pool>> = Vec::new();
    let mut level = |words: &str| {
        let (name, top) = words.split_once(':').unwrap();
        let place = enchants.iter().position(|e| e == name).unwrap_or_else(|| {
            enchants.push(name.to_string());
            enchants.len() - 1
        });
        (place as u8, top.parse().unwrap())
    };
    for line in include_str!("../data/loot.txt").lines() {
        let f: Vec<&str> = line.split(' ').collect();
        match f[0] {
            "T" => {
                assert_eq!(f[1], TABLES[tables.len()].0);
                tables.push(Vec::new());
            }
            "R" => tables.last_mut().unwrap().push(Pool { low: f[1].parse().unwrap(), high: f[2].parse().unwrap(), total: 0, entries: Vec::new() }),
            _ => {
                let item = items.iter().position(|i| i == f[1]).unwrap_or_else(|| {
                    items.push(f[1].to_string());
                    items.len() - 1
                });
                let pool = tables.last_mut().unwrap().last_mut().unwrap();
                let weight = f[2].parse().unwrap();
                pool.total += weight;
                let extra = match f[3] {
                    "count" => Extra::Count(f[4].parse().unwrap(), f[5].parse().unwrap()),
                    "enchant" => Extra::Enchant(f[4].split(',').map(&mut level).collect()),
                    "stew" => Extra::Stew,
                    _ => Extra::One,
                };
                pool.entries.push(Entry { item, weight, extra });
            }
        }
    }
    assert!(items.len() <= SLOTS);
    Book { items, enchants, tables }
});

const FIXED: [&str; 12] = [
    "empty", "iron_ingot", "iron_nugget", "gold_ingot", "gold_nugget", "diamond", "obsidian", "flint_and_steel", "fire_charge", "flint", "tnt", "gold_block",
];
pub const IRON: usize = 1;
pub const IRON_NUGGET: usize = 2;
pub const GOLD: usize = 3;
pub const GOLD_NUGGET: usize = 4;
pub const DIAMOND: usize = 5;
pub const OBSIDIAN: usize = 6;
pub const FLINT_AND_STEEL: usize = 7;
pub const FIRE_CHARGE: usize = 8;
pub const FLINT: usize = 9;
pub const TNT: usize = 10;
pub const GOLD_BLOCK: usize = 11;
const SLOTS: usize = 80;

const WORN: usize = 16;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Gear {
    pub item: u8,
    pub enchant: u8,
    pub level: u8,
}

#[derive(Clone)]
pub struct Haul {
    pub items: [u16; SLOTS],
    gear: [Gear; WORN],
    worn: usize,
}

impl Default for Haul {
    fn default() -> Self {
        Haul { items: [0; SLOTS], gear: [Gear::default(); WORN], worn: 0 }
    }
}

impl Haul {
    pub fn add(&mut self, table: Table, seed: i64) {
        let mut rng = Rng::new(seed as u64);
        for pool in &BOOK.tables[table as usize] {
            for _ in 0..rng.between(pool.low, pool.high) {
                let mut left = if pool.entries.len() == 1 { 0 } else { rng.int(pool.total) };
                for entry in &pool.entries {
                    left -= entry.weight;
                    if left >= 0 {
                        continue;
                    }
                    let count = match &entry.extra {
                        Extra::One => 1,
                        Extra::Count(low, high) => rng.between(*low, *high),
                        Extra::Enchant(levels) => {
                            let (enchant, top) = levels[rng.int(levels.len() as i32) as usize];
                            let level = rng.between(1, top as i32) as u8;
                            if self.worn < WORN {
                                self.gear[self.worn] = Gear { item: entry.item as u8, enchant, level };
                                self.worn += 1;
                            }
                            1
                        }
                        Extra::Stew => {
                            rng.skip(2);
                            1
                        }
                    };
                    self.items[entry.item] += count as u16;
                    break;
                }
            }
        }
        self.items[0] = 0;
    }

    pub fn draw(start: Start, rng: &mut Rng) -> Haul {
        let mut haul = Haul::default();
        let (tables, chests) = tables_of(start);
        for table in tables {
            for _ in 0..chests {
                haul.add(*table, rng.long());
            }
        }
        haul
    }

    pub fn gear(&self) -> &[Gear] {
        &self.gear[..self.worn]
    }

    pub fn count(&self, item: u8, enchant: Option<(u8, u8)>) -> i32 {
        match enchant {
            None => self.items[item as usize] as i32,
            Some((wanted, level)) => self.gear().iter().filter(|g| g.item == item && g.enchant == wanted && g.level >= level).count() as i32,
        }
    }

    pub fn contents(&self) -> Vec<String> {
        let gear = self.gear().iter().map(|g| format!("{} ({})", BOOK.item_label(g.item), BOOK.magic_label(g.enchant, g.level)));
        let plain = self.items.iter().enumerate().filter(|(i, n)| **n > 0 && !self.gear().iter().any(|g| g.item as usize == *i));
        gear.chain(plain.map(|(i, n)| format!("{n} {}", BOOK.item_label(i as u8).to_lowercase()))).collect()
    }

    pub fn iron(&self) -> i32 {
        self.items[IRON] as i32 + self.items[IRON_NUGGET] as i32 / 9
    }

    pub fn has_lighter(&self) -> bool {
        self.items[FLINT_AND_STEEL] > 0 || self.items[FIRE_CHARGE] > 0 || (self.items[FLINT] > 0 && self.iron() > 0)
    }
}

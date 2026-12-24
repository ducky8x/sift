use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PortalKind {
    None,
    Standard,
    Desert,
    Jungle,
    Swamp,
    Mountain,
    Ocean,
    Nether,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShipKind {
    None,
    Beached,
    Ocean,
}

#[derive(Clone)]
pub struct Biome {
    pub name: String,
    pub depth: f32,
    pub scale: f32,
    pub category: u8,
    pub snowy: bool,
    pub mutated: bool,
    pub variant: u8,
    pub village: u8,
    pub portal: PortalKind,
    pub ship: ShipKind,
    pub temple: bool,
    pub treasure: bool,
    pub grass: bool,
}

pub const NO_VILLAGE: u8 = 255;
pub const VILLAGES: [&str; 5] = ["plains", "desert", "savanna", "snowy", "taiga"];
pub const BASALT_DELTAS: u8 = 173;

const CATEGORIES: [&str; 18] = [
    "none", "taiga", "extreme_hills", "jungle", "mesa", "plains", "savanna", "icy", "the_end", "beach", "forest", "ocean", "desert", "river", "swamp", "mushroom",
    "nether", "unknown",
];

pub static BIOMES: LazyLock<Vec<Biome>> = LazyLock::new(|| {
    let blank = Biome {
        name: String::new(),
        depth: 0.1,
        scale: 0.2,
        category: 0,
        snowy: false,
        mutated: false,
        variant: 255,
        village: NO_VILLAGE,
        portal: PortalKind::None,
        ship: ShipKind::None,
        temple: false,
        treasure: false,
        grass: false,
    };
    let mut all = vec![blank; 256];
    for line in include_str!("../data/biomes.txt").lines() {
        let f: Vec<&str> = line.split(' ').collect();
        let id: usize = f[0].parse().unwrap();
        all[id] = Biome {
            name: f[1].to_string(),
            depth: f[2].parse().unwrap(),
            scale: f[3].parse().unwrap(),
            category: CATEGORIES.iter().position(|c| *c == f[5]).unwrap() as u8,
            snowy: f[6] == "1",
            mutated: f[7] == "1",
            variant: f[8].parse::<i32>().unwrap() as u8,
            village: f[9].split(':').next().and_then(|v| VILLAGES.iter().position(|n| *n == v)).map_or(NO_VILLAGE, |v| v as u8),
            portal: match f[10] {
                "standard" => PortalKind::Standard,
                "desert" => PortalKind::Desert,
                "jungle" => PortalKind::Jungle,
                "swamp" => PortalKind::Swamp,
                "mountain" => PortalKind::Mountain,
                "ocean" => PortalKind::Ocean,
                "nether" => PortalKind::Nether,
                _ => PortalKind::None,
            },
            ship: match f[11] {
                "beached" => ShipKind::Beached,
                "ocean" => ShipKind::Ocean,
                _ => ShipKind::None,
            },
            temple: f[12] == "1",
            treasure: f[13] == "1",
            grass: f[16] == "1",
        };
    }
    all
});

#[inline(always)]
pub fn is_shallow(id: u8) -> bool {
    matches!(id, 0 | 10 | 44 | 45 | 46)
}

#[inline(always)]
pub fn is_ocean(id: u8) -> bool {
    matches!(id, 0 | 10 | 24 | 44..=50)
}

#[inline(always)]
pub fn is_spawnable(id: u8) -> bool {
    (id == 1) | (id == 4) | (id == 5) | (id == 18) | (id == 19) | (id == 21) | (id == 22)
}

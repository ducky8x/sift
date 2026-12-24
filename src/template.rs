use std::collections::HashMap;

pub type Pos = (i32, i32, i32);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Bounds {
    pub x0: i32,
    pub y0: i32,
    pub z0: i32,
    pub x1: i32,
    pub y1: i32,
    pub z1: i32,
}

impl Bounds {
    pub fn of(size: Pos, rotation: u8, mirror: bool, pivot: (i32, i32)) -> Self {
        let a = turn((0, 0, 0), rotation, mirror, pivot);
        let b = turn((size.0 - 1, size.1 - 1, size.2 - 1), rotation, mirror, pivot);
        Bounds { x0: a.0.min(b.0), y0: a.1.min(b.1), z0: a.2.min(b.2), x1: a.0.max(b.0), y1: a.1.max(b.1), z1: a.2.max(b.2) }
    }

    pub fn shift(mut self, by: Pos) -> Self {
        self.x0 += by.0;
        self.x1 += by.0;
        self.y0 += by.1;
        self.y1 += by.1;
        self.z0 += by.2;
        self.z1 += by.2;
        self
    }

    pub fn has(&self, p: Pos) -> bool {
        p.0 >= self.x0 && p.0 <= self.x1 && p.1 >= self.y0 && p.1 <= self.y1 && p.2 >= self.z0 && p.2 <= self.z1
    }

    pub fn meets(&self, o: &Bounds) -> bool {
        self.x0 <= o.x1 && self.x1 >= o.x0 && self.y0 <= o.y1 && self.y1 >= o.y0 && self.z0 <= o.z1 && self.z1 >= o.z0
    }

    pub fn within(&self, o: &Bounds) -> bool {
        self.x0 >= o.x0 && self.x1 <= o.x1 && self.y0 >= o.y0 && self.y1 <= o.y1 && self.z0 >= o.z0 && self.z1 <= o.z1
    }

    pub fn center(&self) -> (i32, i32) {
        (self.x0 + (self.x1 - self.x0 + 1) / 2, self.z0 + (self.z1 - self.z0 + 1) / 2)
    }

    pub fn tall(&self) -> i32 {
        self.y1 - self.y0 + 1
    }

    pub fn touches_chunk(&self, cx: i32, cz: i32) -> bool {
        self.x1 >= cx * 16 && self.x0 <= cx * 16 + 15 && self.z1 >= cz * 16 && self.z0 <= cz * 16 + 15
    }
}

#[inline]
pub fn turn(p: Pos, rotation: u8, mirror: bool, pivot: (i32, i32)) -> Pos {
    let (x, y, z) = (if mirror { -p.0 } else { p.0 }, p.1, p.2);
    let (l, m) = pivot;
    match rotation {
        1 => (l + m - z, y, m - l + x),
        2 => (l + l - x, y, m + m - z),
        3 => (l - m + z, y, l + m - x),
        _ => (x, y, z),
    }
}

pub const FACES: [&str; 6] = ["north", "east", "south", "west", "up", "down"];
pub const STEPS: [Pos; 6] = [(0, 0, -1), (1, 0, 0), (0, 0, 1), (-1, 0, 0), (0, 1, 0), (0, -1, 0)];

pub fn face(index: u8, rotation: u8) -> u8 {
    if index < 4 { (index + rotation) & 3 } else { index }
}

pub fn opposite(index: u8) -> u8 {
    [2, 3, 0, 1, 5, 4][index as usize]
}

#[derive(Clone)]
pub struct Jigsaw {
    pub at: Pos,
    pub front: u8,
    pub top: u8,
    pub rollable: bool,
    pub pool: u16,
    pub target: u16,
    pub name: u16,
}

#[derive(Clone)]
pub struct Template {
    pub name: String,
    pub size: Pos,
    pub jigsaws: Vec<Jigsaw>,
    pub chests: Vec<(Pos, String)>,
    pub markers: Vec<(Pos, String)>,
    pub obsidian: Vec<Pos>,
    pub crying: Vec<Pos>,
}

pub struct Names {
    ids: HashMap<String, u16>,
}

impl Names {
    pub fn new() -> Self {
        Names { ids: HashMap::new() }
    }

    pub fn id(&mut self, name: &str) -> u16 {
        let next = self.ids.len() as u16;
        *self.ids.entry(name.to_string()).or_insert(next)
    }
}

impl Default for Names {
    fn default() -> Self {
        Self::new()
    }
}

pub fn parse(text: &str, pools: &mut Names, names: &mut Names) -> Vec<Template> {
    let mut all: Vec<Template> = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split(' ').collect();
        let at = |i: usize| -> Pos { (f[i].parse().unwrap(), f[i + 1].parse().unwrap(), f[i + 2].parse().unwrap()) };
        match f[0] {
            "T" => all.push(Template {
                name: f[1].to_string(),
                size: at(2),
                jigsaws: Vec::new(),
                chests: Vec::new(),
                markers: Vec::new(),
                obsidian: Vec::new(),
                crying: Vec::new(),
            }),
            "J" => all.last_mut().unwrap().jigsaws.push(Jigsaw {
                at: at(1),
                front: FACES.iter().position(|n| *n == f[4]).unwrap() as u8,
                top: FACES.iter().position(|n| *n == f[5]).unwrap() as u8,
                rollable: f[6] == "rollable",
                pool: pools.id(f[7]),
                target: names.id(f[8]),
                name: names.id(f[9]),
            }),
            "C" => all.last_mut().unwrap().chests.push((at(1), f[4].to_string())),
            "D" => all.last_mut().unwrap().markers.push((at(1), f[4].to_string())),
            "O" => all.last_mut().unwrap().obsidian.push(at(1)),
            "K" => all.last_mut().unwrap().crying.push(at(1)),
            _ => {}
        }
    }
    all
}

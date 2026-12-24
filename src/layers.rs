use crate::biome::{BIOMES, Biome, is_ocean, is_shallow};
use crate::noise::Perlin;
use crate::rng::Rng;
use std::sync::LazyLock;

const RIVER: u8 = 7;
const SPECIAL: u16 = 3840;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rect {
    pub x: i32,
    pub z: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn new(x: i32, z: i32, w: i32, h: i32) -> Self {
        Rect { x, z, w, h }
    }

    pub fn len(&self) -> usize {
        (self.w * self.h) as usize
    }

    pub fn is_empty(&self) -> bool {
        self.w <= 0 || self.h <= 0
    }

    pub fn grow(&self, n: i32) -> Self {
        Rect::new(self.x - n, self.z - n, self.w + 2 * n, self.h + 2 * n)
    }

    pub fn half(&self) -> Self {
        let (x, z) = (self.x >> 1, self.z >> 1);
        Rect::new(x, z, ((self.x + self.w - 1) >> 1) - x + 2, ((self.z + self.h - 1) >> 1) - z + 2)
    }

    pub fn union(&self, o: &Rect) -> Self {
        let (x, z) = (self.x.min(o.x), self.z.min(o.z));
        Rect::new(x, z, (self.x + self.w).max(o.x + o.w) - x, (self.z + self.h).max(o.z + o.h) - z)
    }

    #[inline(always)]
    pub fn index(&self, x: i32, z: i32) -> usize {
        ((z - self.z) * self.w + (x - self.x)) as usize
    }

    pub fn contains(&self, x: i32, z: i32) -> bool {
        x >= self.x && z >= self.z && x < self.x + self.w && z < self.z + self.h
    }
}

#[inline(always)]
fn mix(seed: u64, salt: u64) -> u64 {
    seed.wrapping_mul(seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407)).wrapping_add(salt)
}

fn layer_seed(seed: u64, salt: u64) -> u64 {
    let mut n = salt;
    for _ in 0..3 {
        n = mix(n, salt);
    }
    let mut out = seed;
    for _ in 0..3 {
        out = mix(out, n);
    }
    out
}

#[inline(always)]
fn cell_seed(layer: u64, x: i32, z: i32) -> u64 {
    let (x, z) = (x as i64 as u64, z as i64 as u64);
    mix(mix(mix(mix(layer, x), z), x), z)
}

#[inline(always)]
fn pick(state: u64, bound: i64) -> i64 {
    ((state as i64) >> 24).rem_euclid(bound)
}

struct Draws {
    seed: u64,
    seed_step: u64,
    cells: Vec<(u64, u64)>,
}

impl Draws {
    fn new(low: u64, salt: u64, rect: Rect) -> Self {
        let seed = layer_seed(low, salt);
        let next = layer_seed(low | 1 << 48, salt);
        let mut cells = Vec::with_capacity(rect.len());
        for z in rect.z..rect.z + rect.h {
            for x in rect.x..rect.x + rect.w {
                let base = cell_seed(seed, x, z);
                cells.push((base, cell_seed(next, x, z).wrapping_sub(base)));
            }
        }
        Draws { seed, seed_step: next.wrapping_sub(seed), cells }
    }

    #[inline(always)]
    fn layer(&self, high: u64) -> u64 {
        self.seed.wrapping_add(self.seed_step.wrapping_mul(high))
    }

    #[inline(always)]
    fn at(&self, index: usize, high: u64) -> u64 {
        let (base, step) = self.cells[index];
        base.wrapping_add(step.wrapping_mul(high))
    }
}

struct Zoom {
    out: Rect,
    parent: Rect,
    down: Vec<u8>,
    right: Vec<u8>,
    corner: Vec<u8>,
}

impl Zoom {
    fn new(low: u64, salt: u64, out: Rect) -> Self {
        let parent = out.half();
        let seed = layer_seed(low, salt);
        let blocks = ((parent.w - 1) * (parent.h - 1)) as usize;
        let mut down = Vec::with_capacity(blocks);
        let mut right = Vec::with_capacity(blocks);
        let mut corner = Vec::with_capacity(blocks);
        for z in parent.z..parent.z + parent.h - 1 {
            for x in parent.x..parent.x + parent.w - 1 {
                let mut state = cell_seed(seed, x * 2, z * 2);
                down.push(((state >> 24) & 1) as u8);
                state = mix(state, seed);
                right.push(((state >> 24) & 1) as u8);
                state = mix(state, seed);
                corner.push(((state >> 24) & 3) as u8);
            }
        }
        Zoom { out, parent, down, right, corner }
    }

    fn run<T: Copy + PartialEq + Default>(&self, from: &[T], rows: &mut [Vec<T>; 2], to: &mut Vec<T>, fuzzy: bool) {
        let blocks = (self.parent.w - 1) as usize;
        let stride = self.parent.w as usize;
        let wide = blocks * 2;
        let skip = (self.out.x & 1) as usize;
        let width = self.out.w as usize;
        to.clear();
        rows[0].resize(wide, T::default());
        rows[1].resize(wide, T::default());
        let [upper, lower] = rows;
        let first = self.out.z & 1;
        for row in 0..(self.parent.h - 1) as usize {
            let top = &from[row * stride..row * stride + stride];
            let bottom = &from[(row + 1) * stride..(row + 1) * stride + stride];
            let at = row * blocks;
            let down = &self.down[at..at + blocks];
            let right = &self.right[at..at + blocks];
            let corner = &self.corner[at..at + blocks];
            let up = &mut upper[..wide];
            let low = &mut lower[..wide];
            for i in 0..blocks {
                let (a, b, c, d) = (top[i], top[i + 1], bottom[i], bottom[i + 1]);
                up[i * 2] = a;
                up[i * 2 + 1] = if right[i] == 0 { a } else { b };
                low[i * 2] = if down[i] == 0 { a } else { c };
                let left = if corner[i] & 1 == 0 { a } else { b };
                let other = if corner[i] & 1 == 0 { c } else { d };
                let random = if corner[i] & 2 == 0 { left } else { other };
                low[i * 2 + 1] = if fuzzy { random } else { majority(a, b, c, d, random) };
            }
            let z = row as i32 * 2 - first;
            if z >= 0 && z < self.out.h {
                to.extend_from_slice(&up[skip..skip + width]);
            }
            if z + 1 >= 0 && z + 1 < self.out.h {
                to.extend_from_slice(&low[skip..skip + width]);
            }
        }
    }
}

#[inline(always)]
fn majority<T: Copy + PartialEq>(a: T, b: T, c: T, d: T, random: T) -> T {
    let (ab, ac, ad, bc, bd, cd) = (a == b, a == c, a == d, b == c, b == d, c == d);
    let split = (ab & cd & !ac) | (ac & bd & !ab) | (ad & bc & !ab);
    let first = ab | ac | ad;
    let second = bc | bd;
    let pair = if first {
        a
    } else if second {
        b
    } else {
        c
    };
    if split | !(first | second | cd) { random } else { pair }
}

struct Tables {
    category: [u8; 256],
    snowy: [bool; 256],
    mutant: [u8; 256],
}

static TABLES: LazyLock<Tables> = LazyLock::new(|| {
    let all: &Vec<Biome> = &BIOMES;
    Tables {
        category: std::array::from_fn(|i| all[i].category),
        snowy: std::array::from_fn(|i| all[i].snowy),
        mutant: std::array::from_fn(|i| if all[i].mutated || all[i].variant == 255 { i as u8 } else { all[i].variant }),
    }
});

impl Tables {
    #[inline(always)]
    fn same(&self, a: u8, b: u8) -> bool {
        if a == b {
            true
        } else if a == 38 || a == 39 {
            b == 38 || b == 39
        } else {
            self.category[a as usize] != 0 && self.category[a as usize] == self.category[b as usize]
        }
    }
}

fn shallow(v: u16) -> bool {
    is_shallow(if v > 255 { 255 } else { v as u8 })
}

fn islands(from: &[u16], parent: Rect, draws: &Draws, high: u64, to: &mut Vec<u16>) {
    let out = parent.grow(-1);
    let layer = draws.layer(high);
    let w = parent.w as usize;
    to.clear();
    for z in 0..out.h as usize {
        for x in 0..out.w as usize {
            let at = (z + 1) * w + x + 1;
            let m = from[at];
            let (nw, ne, sw, se) = (from[at - w - 1], from[at - w + 1], from[at + w - 1], from[at + w + 1]);
            let (onw, one, osw, ose) = (shallow(nw), shallow(ne), shallow(sw), shallow(se));
            let center = shallow(m);
            let oceans = onw & one & osw & ose;
            if center && oceans {
                to.push(m);
                continue;
            }
            let mut state = draws.at(z * out.w as usize + x, high);
            if !center {
                if (onw | one | osw | ose) && pick(state, 5) == 0 {
                    let source = if onw {
                        nw
                    } else if osw {
                        sw
                    } else if one {
                        ne
                    } else {
                        se
                    };
                    to.push(if m == 4 { 4 } else { source });
                } else {
                    to.push(m);
                }
                continue;
            }
            let mut count = 1;
            let mut chosen = 1;
            for (ocean, value) in [(onw, nw), (one, ne), (osw, sw), (ose, se)] {
                if !ocean {
                    if pick(state, count) == 0 {
                        chosen = value;
                    }
                    count += 1;
                    state = mix(state, layer);
                }
            }
            to.push(if pick(state, 3) == 0 || chosen == 4 { chosen } else { m });
        }
    }
}

fn cross(from: &[u16], parent: Rect, to: &mut Vec<u16>, rule: impl Fn(u16, [u16; 4], usize) -> u16) {
    let out = parent.grow(-1);
    let w = parent.w as usize;
    to.clear();
    for z in 0..out.h as usize {
        for x in 0..out.w as usize {
            let at = (z + 1) * w + x + 1;
            to.push(rule(from[at], [from[at - w], from[at + 1], from[at + w], from[at - 1]], z * out.w as usize + x));
        }
    }
}

const RING: i32 = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wet {
    Any,
    Sea(usize),
    Coast(usize),
}

struct Quick {
    island_rect: Rect,
    island: Draws,
    fuzzy: Zoom,
    add1: Draws,
    zoom1: Zoom,
    adds: [Draws; 3],
    thin: Draws,
    add3: Draws,
    special: Draws,
    zoom2: Zoom,
    zoom3: Zoom,
    add4: Draws,
}

fn trimmed(from: &[u16], rect: Rect, to: &mut Vec<u16>, mut rule: impl FnMut(&[u16], usize, usize) -> u16) {
    let (w, h) = (rect.w as usize, rect.h as usize);
    to.clear();
    to.extend_from_slice(from);
    for z in 1..h - 1 {
        for x in 1..w - 1 {
            to[z * w + x] = rule(from, z * w + x, w);
        }
    }
}

fn island_rule(draws: &Draws, layer: u64, high: u64) -> impl FnMut(&[u16], usize, usize) -> u16 {
    move |from, at, w| {
        let m = from[at];
        let near = [from[at - w - 1], from[at - w + 1], from[at + w - 1], from[at + w + 1]];
        let ocean = near.map(|v| v == 0);
        let count = ocean.iter().filter(|v| **v).count();
        if m != 0 {
            if count == 0 || m == 4 || pick(draws.at(at, high), 5) != 0 { m } else { 0 }
        } else if count == 4 {
            m
        } else {
            let mut state = draws.at(at, high);
            let mut seen = 1;
            let mut chosen = 1;
            for value in near {
                if value != 0 {
                    if pick(state, seen) == 0 {
                        chosen = value;
                    }
                    seen += 1;
                    state = mix(state, layer);
                }
            }
            if pick(state, 3) == 0 || chosen == 4 { chosen } else { m }
        }
    }
}

impl Quick {
    fn new(low: u64, rect: Rect) -> Self {
        let zoom3 = Zoom::new(low, 2003, rect.grow(1));
        let zoom2 = Zoom::new(low, 2002, zoom3.parent);
        let zoom1 = Zoom::new(low, 2001, zoom2.parent.grow(RING));
        let fuzzy = Zoom::new(low, 2000, zoom1.parent.grow(1));
        let level = zoom1.out;
        let island_rect = fuzzy.parent;
        Quick {
            island_rect,
            island: Draws::new(low, 1, island_rect),
            add1: Draws::new(low, 1, fuzzy.out),
            adds: [2, 50, 70].map(|salt| Draws::new(low, salt, level)),
            thin: Draws::new(low, 2, level),
            add3: Draws::new(low, 3, level),
            special: Draws::new(low, 3, zoom2.parent),
            add4: Draws::new(low, 4, zoom3.out),
            fuzzy,
            zoom1,
            zoom2,
            zoom3,
        }
    }

    fn sources(&self) -> Vec<u8> {
        let (mut a, mut b, mut rows) = (Vec::new(), Vec::new(), [Vec::new(), Vec::new()]);
        let level = self.zoom1.out;
        let names: Vec<u8> = (0..level.len()).map(|i| i as u8).collect();
        crop(&names, level, self.zoom2.parent, &mut b);
        self.zoom2.run(&b, &mut rows, &mut a, false);
        self.zoom3.run(&a, &mut rows, &mut b, false);
        crop(&b, self.zoom3.out, self.zoom3.out.grow(-1), &mut a);
        a
    }

    fn run(&self, coarse: &Coarse, high: u64, s: &mut Scratch, wet: Wet) -> bool {
        let (mut a, mut b, mut c) = (std::mem::take(&mut s.wide_a), std::mem::take(&mut s.wide_b), std::mem::take(&mut s.wide_c));
        a.clear();
        for z in 0..self.island_rect.h {
            for x in 0..self.island_rect.w {
                let index = (z * self.island_rect.w + x) as usize;
                let origin = self.island_rect.x + x == 0 && self.island_rect.z + z == 0;
                a.push((origin || pick(self.island.at(index, high), 10) == 0) as u16);
            }
        }
        self.fuzzy.run(&a, &mut s.wide_rows, &mut b, true);
        trimmed(&b, self.fuzzy.out, &mut a, island_rule(&self.add1, self.add1.layer(high), high));
        crop(&a, self.fuzzy.out, self.zoom1.parent, &mut c);
        self.zoom1.run(&c, &mut s.wide_rows, &mut b, false);
        let level = self.zoom1.out;
        for draws in &self.adds {
            trimmed(&b, level, &mut a, island_rule(draws, draws.layer(high), high));
            std::mem::swap(&mut a, &mut b);
        }
        let w = level.w as usize;
        let hopeless = match wet {
            Wet::Any => false,
            Wet::Sea(at) => b[at] != 0,
            Wet::Coast(at) => {
                let near = [b[at], b[at - 1], b[at + 1], b[at - w], b[at + w]];
                !near.contains(&0) || near == [0; 5]
            }
        };
        if hopeless {
            (s.wide_a, s.wide_b, s.wide_c) = (a, b, c);
            return false;
        }
        trimmed(&b, level, &mut a, |v, at, w| if (v[at] | v[at - w] | v[at + 1] | v[at + w] | v[at - 1]) == 0 && pick(self.thin.at(at, high), 2) == 0 { 1 } else { v[at] });
        for (i, v) in a.iter_mut().enumerate() {
            if *v != 0 {
                *v = match pick(self.thin.at(i, high), 6) {
                    0 => 4,
                    1 => 3,
                    _ => 1,
                };
            }
        }
        trimmed(&a, level, &mut b, island_rule(&self.add3, self.add3.layer(high), high));
        trimmed(&b, level, &mut a, |v, at, w| if v[at] == 1 && [v[at - w], v[at + 1], v[at + w], v[at - 1]].iter().any(|n| *n == 3 || *n == 4) { 2 } else { v[at] });
        trimmed(&a, level, &mut b, |v, at, w| if v[at] == 4 && [v[at - w], v[at + 1], v[at + w], v[at - 1]].iter().any(|n| *n == 1 || *n == 2) { 3 } else { v[at] });
        crop(&b, level, self.zoom2.parent, &mut a);
        let layer = self.special.layer(high);
        for (i, v) in a.iter_mut().enumerate() {
            if *v != 0 {
                let state = self.special.at(i, high);
                if pick(state, 13) == 0 {
                    *v |= (((1 + pick(mix(state, layer), 15)) << 8) as u16) & SPECIAL;
                }
            }
        }
        self.zoom2.run(&a, &mut s.wide_rows, &mut b, false);
        self.zoom3.run(&b, &mut s.wide_rows, &mut a, false);
        trimmed(&a, self.zoom3.out, &mut b, island_rule(&self.add4, self.add4.layer(high), high));
        let w = self.zoom3.out.w as usize;
        s.root.clear();
        s.stream.clear();
        for z in 0..coarse.rect.h as usize {
            for x in 0..coarse.rect.w as usize {
                let at = (z + 1) * w + x + 1;
                let i = z * coarse.rect.w as usize + x;
                let mut v = b[at];
                if v == 0 {
                    s.stream.push(0);
                    if b[at - w] | b[at + 1] | b[at + w] | b[at - 1] == 0 {
                        v = 24;
                    }
                } else {
                    s.stream.push(pick(coarse.river.at(i, high), 299999) as i32 + 2);
                }
                s.root.push(coarse.init(i, v, high));
            }
        }
        s.wide_a = a;
        s.wide_b = b;
        s.wide_c = c;
        true
    }
}

struct Coarse {
    rect: Rect,
    island_rect: Rect,
    island: Draws,
    fuzzy: Zoom,
    add1: Draws,
    zoom1: Zoom,
    add2: Draws,
    add50: Draws,
    add70: Draws,
    thin: Draws,
    snow: Draws,
    add3: Draws,
    special: Draws,
    zoom2: Zoom,
    zoom3: Zoom,
    add4: Draws,
    mushroom: Draws,
    river: Draws,
    biome: Draws,
    rare: Draws,
}

impl Coarse {
    fn new(low: u64, rect: Rect) -> Self {
        let deep = rect.grow(1);
        let mushroom = deep.grow(1);
        let add4 = mushroom.grow(1);
        let zoom3 = Zoom::new(low, 2003, add4);
        let zoom2 = Zoom::new(low, 2002, zoom3.parent);
        let special = zoom2.parent;
        let warm = special.grow(1);
        let add3 = warm.grow(1);
        let snow = add3.grow(1);
        let thin = snow;
        let add70 = thin.grow(1);
        let add50 = add70.grow(1);
        let add2 = add50.grow(1);
        let zoom1 = Zoom::new(low, 2001, add2.grow(1));
        let add1 = zoom1.parent;
        let fuzzy = Zoom::new(low, 2000, add1.grow(1));
        let island_rect = fuzzy.parent;
        Coarse {
            rect,
            island_rect,
            island: Draws::new(low, 1, island_rect),
            fuzzy,
            add1: Draws::new(low, 1, add1),
            zoom1,
            add2: Draws::new(low, 2, add2),
            add50: Draws::new(low, 50, add50),
            add70: Draws::new(low, 70, add70),
            thin: Draws::new(low, 2, thin),
            snow: Draws::new(low, 2, snow),
            add3: Draws::new(low, 3, add3),
            special: Draws::new(low, 3, special),
            zoom2,
            zoom3,
            add4: Draws::new(low, 4, mushroom),
            mushroom: Draws::new(low, 5, deep),
            river: Draws::new(low, 100, rect),
            biome: Draws::new(low, 200, rect),
            rare: Draws::new(low, 1001, rect),
        }
    }

    fn run(&self, high: u64, s: &mut Scratch) {
        let (mut a, mut b) = (std::mem::take(&mut s.wide_a), std::mem::take(&mut s.wide_b));
        a.clear();
        for z in 0..self.island_rect.h {
            for x in 0..self.island_rect.w {
                let index = (z * self.island_rect.w + x) as usize;
                let origin = self.island_rect.x + x == 0 && self.island_rect.z + z == 0;
                a.push((origin || pick(self.island.at(index, high), 10) == 0) as u16);
            }
        }
        self.fuzzy.run(&a, &mut s.wide_rows, &mut b, true);
        islands(&b, self.fuzzy.out, &self.add1, high, &mut a);
        self.zoom1.run(&a, &mut s.wide_rows, &mut b, false);
        let mut rect = self.zoom1.out;
        islands(&b, rect, &self.add2, high, &mut a);
        rect = rect.grow(-1);
        islands(&a, rect, &self.add50, high, &mut b);
        rect = rect.grow(-1);
        islands(&b, rect, &self.add70, high, &mut a);
        rect = rect.grow(-1);
        cross(&a, rect, &mut b, |m, n, i| {
            if shallow(m) && n.iter().all(|v| shallow(*v)) && pick(self.thin.at(i, high), 2) == 0 { 1 } else { m }
        });
        for (i, v) in b.iter_mut().enumerate() {
            if !shallow(*v) {
                *v = match pick(self.snow.at(i, high), 6) {
                    0 => 4,
                    1 => 3,
                    _ => 1,
                };
            }
        }
        rect = rect.grow(-1);
        islands(&b, rect, &self.add3, high, &mut a);
        rect = rect.grow(-1);
        cross(&a, rect, &mut b, |m, n, _| if m == 1 && n.iter().any(|v| *v == 3 || *v == 4) { 2 } else { m });
        rect = rect.grow(-1);
        cross(&b, rect, &mut a, |m, n, _| if m == 4 && n.iter().any(|v| *v == 1 || *v == 2) { 3 } else { m });
        let layer = self.special.layer(high);
        for (i, v) in a.iter_mut().enumerate() {
            if !shallow(*v) {
                let state = self.special.at(i, high);
                if pick(state, 13) == 0 {
                    *v |= (((1 + pick(mix(state, layer), 15)) << 8) as u16) & SPECIAL;
                }
            }
        }
        self.zoom2.run(&a, &mut s.wide_rows, &mut b, false);
        self.zoom3.run(&b, &mut s.wide_rows, &mut a, false);
        rect = self.zoom3.out;
        islands(&a, rect, &self.add4, high, &mut b);
        rect = rect.grow(-1);
        cross_corners(&b, rect, &mut a, |m, n, i| if shallow(m) && n.iter().all(|v| shallow(*v)) && pick(self.mushroom.at(i, high), 100) == 0 { 14 } else { m });
        rect = rect.grow(-1);
        cross(&a, rect, &mut b, |m, n, _| if shallow(m) && n.iter().all(|v| shallow(*v)) { 24 } else { m });
        s.root.clear();
        s.stream.clear();
        for (i, v) in b.iter().enumerate() {
            s.stream.push(if shallow(*v) { 0 } else { pick(self.river.at(i, high), 299999) as i32 + 2 });
            s.root.push(self.init(i, *v, high));
        }
        s.wide_a = a;
        s.wide_b = b;
    }

    #[inline(always)]
    fn init(&self, index: usize, value: u16, high: u64) -> u8 {
        let special = value & SPECIAL != 0;
        let value = (value & !SPECIAL) as u8;
        if is_ocean(value) || value == 14 {
            return value;
        }
        let state = self.biome.at(index, high);
        match value {
            1 if special => [39, 38, 38][pick(state, 3) as usize],
            1 => [2, 2, 2, 35, 35, 1][pick(state, 6) as usize],
            2 if special => {
                if pick(self.rare.at(index, high), 10) == 0 {
                    168
                } else {
                    21
                }
            }
            2 => [4, 29, 3, 1, 27, 6][pick(state, 6) as usize],
            3 if special => 32,
            3 => [4, 3, 5, 1][pick(state, 4) as usize],
            4 => [12, 12, 12, 30][pick(state, 4) as usize],
            _ => 14,
        }
    }
}

fn cross_corners(from: &[u16], parent: Rect, to: &mut Vec<u16>, rule: impl Fn(u16, [u16; 4], usize) -> u16) {
    let out = parent.grow(-1);
    let w = parent.w as usize;
    to.clear();
    for z in 0..out.h as usize {
        for x in 0..out.w as usize {
            let at = (z + 1) * w + x + 1;
            to.push(rule(from[at], [from[at - w - 1], from[at - w + 1], from[at + w - 1], from[at + w + 1]], z * out.w as usize + x));
        }
    }
}

struct Fine {
    out: Rect,
    down: [Zoom; 2],
    hills: Draws,
    spot: Draws,
    zoom32: Zoom,
    add: Draws,
    zoom16: Zoom,
    zoom8: Zoom,
    zoom4: Zoom,
    soften: Vec<u8>,
    stream_down: [Zoom; 2],
    stream: [Zoom; 4],
    stream_soften: Vec<u8>,
    ocean: OnceOcean,
}

type OnceOcean = std::cell::OnceCell<Vec<u8>>;

fn coin(low: u64, salt: u64, rect: Rect) -> Vec<u8> {
    let seed = layer_seed(low, salt);
    let mut out = Vec::with_capacity(rect.len());
    for z in rect.z..rect.z + rect.h {
        for x in rect.x..rect.x + rect.w {
            out.push(((cell_seed(seed, x, z) >> 24) & 1) as u8);
        }
    }
    out
}

impl Fine {
    fn new(low: u64, out: Rect) -> Self {
        let zoom4 = Zoom::new(low, 1003, out.grow(1));
        let zoom8 = Zoom::new(low, 1002, zoom4.parent);
        let zoom16 = Zoom::new(low, 1001, zoom8.parent.grow(1));
        let zoom32 = Zoom::new(low, 1000, zoom16.parent.grow(1));
        let hills = zoom32.parent;
        let down64 = Zoom::new(low, 1001, hills.grow(2));
        let down128 = Zoom::new(low, 1000, down64.parent);
        let s4 = Zoom::new(low, 1003, out.grow(2));
        let s8 = Zoom::new(low, 1002, s4.parent);
        let s16 = Zoom::new(low, 1001, s8.parent);
        let s32 = Zoom::new(low, 1000, s16.parent);
        let sd64 = Zoom::new(low, 1001, s32.parent.union(&hills));
        let sd128 = Zoom::new(low, 1000, sd64.parent);
        Fine {
            out,
            hills: Draws::new(low, 1000, hills),
            spot: Draws::new(low, 1001, hills),
            add: Draws::new(low, 3, zoom16.parent),
            down: [down128, down64],
            zoom32,
            zoom16,
            zoom8,
            zoom4,
            soften: coin(low, 1000, out),
            stream_down: [sd128, sd64],
            stream: [s32, s16, s8, s4],
            stream_soften: coin(low, 1000, out),
            ocean: OnceOcean::new(),
        }
    }

    fn need(&self) -> Rect {
        self.down[0].parent.union(&self.stream_down[0].parent)
    }

    fn shape(&self, coarse: Rect, high: u64, s: &mut Scratch) {
        let t = &*TABLES;
        let mut a = std::mem::take(&mut s.a);
        let mut b = std::mem::take(&mut s.b);
        let mut mid = std::mem::take(&mut s.mid);
        let mut wide = std::mem::take(&mut s.long);
        let mut stream = std::mem::take(&mut s.long_b);
        crop(&s.root, coarse, self.down[0].parent, &mut a);
        self.down[0].run(&a, &mut s.rows, &mut b, false);
        self.down[1].run(&b, &mut s.rows, &mut a, false);
        edges(t, &a, self.down[1].out, &mut b);
        crop(&s.stream, coarse, self.stream_down[0].parent, &mut wide);
        self.stream_down[0].run(&wide, &mut s.long_rows, &mut stream, false);
        self.stream_down[1].run(&stream, &mut s.long_rows, &mut wide, false);
        self.raise(t, &b, &wide, high, &mut a);
        self.zoom32.run(&a, &mut s.rows, &mut b, false);
        self.regrow(&b, high, &mut a);
        self.zoom16.run(&a, &mut s.rows, &mut b, false);
        shores(t, &b, self.zoom16.out, &mut mid);
        s.a = a;
        s.b = b;
        s.mid = mid;
        s.long = wide;
        s.long_b = stream;
    }

    fn trace(&self, root: Rect, labels: &[u8]) -> (Rect, Vec<u8>) {
        let (mut a, mut b, mut rows) = (Vec::new(), Vec::new(), [Vec::new(), Vec::new()]);
        let mut rect = root;
        a.extend_from_slice(labels);
        for zoom in [&self.down[0], &self.down[1], &self.zoom32, &self.zoom16] {
            crop(&a, rect, zoom.parent, &mut b);
            zoom.run(&b, &mut rows, &mut a, false);
            rect = zoom.out;
        }
        (rect, a)
    }

    fn detail(&self, s: &mut Scratch) {
        let mut a = std::mem::take(&mut s.a);
        let mut b = std::mem::take(&mut s.b);
        let mut stream = std::mem::take(&mut s.long_b);
        self.zoom8.run(&s.mid, &mut s.rows, &mut b, false);
        self.zoom4.run(&b, &mut s.rows, &mut a, false);
        soften(&a, self.zoom4.out, &self.soften, &mut s.out);
        crop(&s.long, self.stream_down[1].out, self.stream[0].parent, &mut stream);
        compact(&stream, &mut s.codes, &mut a);
        self.stream[0].run(&a, &mut s.rows, &mut b, false);
        self.stream[1].run(&b, &mut s.rows, &mut a, false);
        self.stream[2].run(&a, &mut s.rows, &mut b, false);
        self.stream[3].run(&b, &mut s.rows, &mut a, false);
        rivers(&a, self.stream[3].out, &mut b);
        soften(&b, self.stream[3].out.grow(-1), &self.stream_soften, &mut a);
        for (v, r) in s.out.iter_mut().zip(&a) {
            let k = *v;
            let special = if k == 12 {
                11
            } else if (k == 14) | (k == 15) {
                15
            } else {
                RIVER
            };
            let ocean = (k == 0) | (k == 24);
            *v = if (*r == RIVER) & !ocean { special } else { k };
        }
        s.a = a;
        s.b = b;
        s.long_b = stream;
    }

    fn raise(&self, t: &Tables, from: &[u8], stream: &[i32], high: u64, to: &mut Vec<u8>) {
        let out = self.zoom32.parent;
        let parent = out.grow(1);
        let w = parent.w as usize;
        let layer = self.hills.layer(high);
        to.clear();
        for z in 0..out.h {
            for x in 0..out.w {
                let index = (z * out.w + x) as usize;
                let at = (z + 1) as usize * w + x as usize + 1;
                let k = from[at];
                let l = stream[self.stream_down[1].out.index(out.x + x, out.z + z)];
                let value = self.hill(t, k, l, self.hills.at(index, high), layer, [from[at - w], from[at + 1], from[at - 1], from[at + w]]);
                to.push(if value == 1 && pick(self.spot.at(index, high), 57) == 0 { 129 } else { value });
            }
        }
    }

    #[inline(always)]
    fn hill(&self, t: &Tables, k: u8, l: i32, state: u64, layer: u64, near: [u8; 4]) -> u8 {
        let m = (l - 2) % 29;
        if !is_shallow(k) && l >= 2 && m == 1 {
            return t.mutant[k as usize];
        }
        if pick(state, 3) != 0 && m != 0 {
            return k;
        }
        let state = mix(state, layer);
        let mut n = match k {
            2 => 17,
            4 => 18,
            27 => 28,
            29 => 1,
            5 => 19,
            32 => 33,
            30 => 31,
            1 => {
                if pick(state, 3) == 0 {
                    18
                } else {
                    4
                }
            }
            12 => 13,
            21 => 22,
            168 => 169,
            0 => 24,
            3 => 34,
            35 => 36,
            37..=39 => 37,
            24 if pick(state, 3) == 0 => {
                if pick(mix(state, layer), 2) == 0 {
                    1
                } else {
                    4
                }
            }
            _ => k,
        };
        if m == 0 && n != k {
            let variant = BIOMES[n as usize].variant;
            n = if variant == 255 { k } else { variant };
        }
        if n != k && near.iter().filter(|v| t.same(**v, k)).count() >= 3 { n } else { k }
    }

    fn regrow(&self, from: &[u8], high: u64, to: &mut Vec<u8>) {
        let parent = self.zoom32.out;
        let out = parent.grow(-1);
        let w = parent.w as usize;
        let layer = self.add.layer(high);
        to.clear();
        for z in 0..out.h as usize {
            for x in 0..out.w as usize {
                let at = (z + 1) * w + x + 1;
                let m = from[at];
                let (nw, ne, sw, se) = (from[at - w - 1], from[at - w + 1], from[at + w - 1], from[at + w + 1]);
                let around = (nw == 0) as u8 + (ne == 0) as u8 + (sw == 0) as u8 + (se == 0) as u8;
                if (m == 0 && around == 4) || (m != 0 && around == 0) {
                    to.push(m);
                    continue;
                }
                let mut state = self.add.at(z * out.w as usize + x, high);
                if m != 0 {
                    to.push(if pick(state, 5) == 0 && m != 4 { 0 } else { m });
                    continue;
                }
                let mut count = 1;
                let mut chosen = 1;
                for value in [nw, ne, sw, se] {
                    if value != 0 {
                        if pick(state, count) == 0 {
                            chosen = value;
                        }
                        count += 1;
                        state = mix(state, layer);
                    }
                }
                to.push(if pick(state, 3) == 0 || chosen == 4 { chosen } else { m });
            }
        }
    }
}

fn crop<T: Copy>(from: &[T], outer: Rect, inner: Rect, to: &mut Vec<T>) {
    to.clear();
    for z in inner.z..inner.z + inner.h {
        let at = outer.index(inner.x, z);
        to.extend_from_slice(&from[at..at + inner.w as usize]);
    }
}

fn compact(from: &[i32], codes: &mut Vec<i32>, to: &mut Vec<u8>) {
    codes.clear();
    to.clear();
    for v in from {
        if *v == 0 {
            to.push(0);
            continue;
        }
        let slot = codes.iter().rposition(|c| c == v).unwrap_or_else(|| {
            codes.push(*v);
            codes.len() - 1
        });
        to.push((2 + (slot % 126) * 2 + (*v & 1) as usize) as u8);
    }
}

fn edges(t: &Tables, from: &[u8], parent: Rect, to: &mut Vec<u8>) {
    let out = parent.grow(-1);
    let w = parent.w as usize;
    to.clear();
    for z in 0..out.h as usize {
        for x in 0..out.w as usize {
            let at = (z + 1) * w + x + 1;
            let m = from[at];
            let near = [from[at - w], from[at + 1], from[at + w], from[at - 1]];
            to.push(match m {
                38 | 39 if !near.iter().all(|v| t.same(*v, m)) => 37,
                32 if !near.iter().all(|v| t.same(*v, m)) => 5,
                2 if near.contains(&12) => 34,
                6 if near.iter().any(|v| matches!(v, 2 | 30 | 12)) => 1,
                6 if near.iter().any(|v| matches!(v, 21 | 168)) => 23,
                _ => m,
            });
        }
    }
}

fn shores(t: &Tables, from: &[u8], parent: Rect, to: &mut Vec<u8>) {
    let out = parent.grow(-1);
    let w = parent.w as usize;
    let jungle = t.category[21];
    let friendly = |v: u8| t.category[v as usize] == jungle || v == 4 || v == 5 || is_ocean(v);
    let mesa = |v: u8| matches!(v, 37 | 38 | 39 | 165 | 166 | 167);
    to.clear();
    for z in 0..out.h as usize {
        let row = (z + 1) * w;
        for x in 1..=out.w as usize {
            let at = row + x;
            let m = from[at];
            let near = [from[at - w], from[at + 1], from[at + w], from[at - 1]];
            if near == [m; 4] || m == 0 || m == 24 {
                to.push(m);
                continue;
            }
            let ocean = near.iter().any(|v| *v == 0 || *v == 24);
            to.push(if m == 14 {
                if near.contains(&0) { 15 } else { m }
            } else if t.category[m as usize] == jungle {
                if !near.iter().all(|v| friendly(*v)) {
                    23
                } else if ocean {
                    16
                } else {
                    m
                }
            } else if matches!(m, 3 | 34 | 20) {
                if ocean { 25 } else { m }
            } else if t.snowy[m as usize] {
                if ocean { 26 } else { m }
            } else if m == 37 || m == 38 {
                if !ocean && !near.iter().all(|v| mesa(*v)) { 2 } else { m }
            } else if ocean && m != RIVER && m != 6 {
                16
            } else {
                m
            });
        }
    }
}

fn soften(from: &[u8], parent: Rect, coins: &[u8], to: &mut Vec<u8>) {
    let out = parent.grow(-1);
    let (w, ow) = (parent.w as usize, out.w as usize);
    to.resize(out.len(), 0);
    for z in 0..out.h as usize {
        let at = (z + 1) * w + 1;
        let north = &from[at - w..at - w + ow];
        let south = &from[at + w..at + w + ow];
        let west = &from[at - 1..at - 1 + ow];
        let east = &from[at + 1..at + 1 + ow];
        let center = &from[at..at + ow];
        let coins = &coins[z * ow..z * ow + ow];
        let row = &mut to[z * ow..z * ow + ow];
        for x in 0..ow {
            let flat = east[x] == west[x];
            let tall = north[x] == south[x];
            let use_west = flat & (!tall | (coins[x] == 0));
            let value = if tall { north[x] } else { center[x] };
            row[x] = if use_west { west[x] } else { value };
        }
    }
}

fn rivers(from: &[u8], parent: Rect, to: &mut Vec<u8>) {
    let out = parent.grow(-1);
    let (w, ow) = (parent.w as usize, out.w as usize);
    to.resize(out.len(), 0);
    let class = |v: u8| if v >= 2 { 2 + (v & 1) } else { v };
    for z in 0..out.h as usize {
        let at = (z + 1) * w + 1;
        let north = &from[at - w..at - w + ow];
        let south = &from[at + w..at + w + ow];
        let west = &from[at - 1..at - 1 + ow];
        let east = &from[at + 1..at + 1 + ow];
        let center = &from[at..at + ow];
        let row = &mut to[z * ow..z * ow + ow];
        for x in 0..ow {
            let c = class(center[x]);
            let calm = (c == class(north[x])) & (c == class(south[x])) & (c == class(west[x])) & (c == class(east[x]));
            row[x] = if calm { 255 } else { RIVER };
        }
    }
}

pub struct Hunch {
    climate: Draws,
    level: Rect,
    biome: Draws,
    sources: Vec<(usize, usize)>,
    rows: Vec<[f32; 32]>,
    near: Vec<f32>,
    band: Vec<f32>,
    point: usize,
}

pub struct Outlook {
    pub rows: [f32; 32],
    pub share: f32,
    pub point: u8,
}

impl Hunch {
    pub fn new(sisters: &Sisters, point: usize, area: usize, window: Rect) -> Self {
        let low = sisters.low;
        let root = sisters.coarse.rect;
        let labels: Vec<u8> = (0..root.len()).map(|i| i as u8).collect();
        let (shape, map) = sisters.fine[area].trace(root, &labels);
        let (spot, own) = sisters.fine[point].trace(root, &labels);
        let mut used: Vec<u8> = Vec::new();
        let mut slot = |label: u8| {
            used.iter().position(|l| *l == label).unwrap_or_else(|| {
                used.push(label);
                used.len() - 1
            })
        };
        let point = slot(own[spot.len() / 2]);
        let (mut rows, mut near, mut band) = (Vec::new(), Vec::new(), Vec::new());
        for z in -16..16 {
            for x in -16..16 {
                let at = slot(map[shape.index(x, z)]);
                if at >= rows.len() {
                    rows.resize(at + 1, [0.0; 32]);
                    near.resize(at + 1, 0.0);
                    band.resize(at + 1, 0.0);
                }
                rows[at][(z + 16) as usize] += 1.0;
                near[at] += window.contains(x, z) as i32 as f32;
                band[at] += (z >= window.z && z < window.z + window.h) as i32 as f32;
            }
        }
        let zoom3 = Zoom::new(low, 2003, root);
        let zoom2 = Zoom::new(low, 2002, zoom3.parent);
        let level = zoom2.parent.grow(1);
        let names: Vec<u8> = (0..zoom2.parent.len()).map(|i| i as u8).collect();
        let (mut lines, mut a, mut b) = ([Vec::new(), Vec::new()], Vec::new(), Vec::new());
        zoom2.run(&names, &mut lines, &mut a, false);
        zoom3.run(&a, &mut lines, &mut b, false);
        let sources = used
            .iter()
            .map(|label| {
                let from = b[*label as usize] as i32;
                let (x, z) = (from % zoom2.parent.w, from / zoom2.parent.w);
                (*label as usize, ((z + 1) * level.w + x + 1) as usize)
            })
            .collect();
        Hunch { climate: Draws::new(low, 2, level), level, biome: Draws::new(low, 200, root), sources, rows, near, band, point }
    }

    pub fn look(&self, high: u64) -> Outlook {
        let mut heat = [0u8; 64];
        for (at, slot) in heat.iter_mut().enumerate().take(self.level.len()) {
            *slot = match pick(self.climate.at(at, high), 6) {
                0 => 4,
                1 => 3,
                _ => 1,
            };
        }
        let w = self.level.w as usize;
        let mut out = Outlook { rows: [0.0; 32], share: 0.0, point: 0 };
        let (mut near, mut band) = (0.0, 0.01);
        for (i, (cell, from)) in self.sources.iter().enumerate() {
            let around = [heat[from - w], heat[from + 1], heat[from + w], heat[from - 1]];
            let state = self.biome.at(*cell, high);
            let (six, four) = (pick(state, 6) as usize, pick(state, 4) as usize);
            let id = match heat[*from] {
                1 if around == [1; 4] => [2, 2, 2, 35, 35, 1][six],
                1 => [4, 29, 3, 1, 27, 6][six],
                4 if !around.contains(&1) => [12, 12, 12, 30][four],
                _ => [4, 3, 5, 1][four],
            };
            if i == self.point {
                out.point = id;
            }
            if crate::biome::is_spawnable(id) && i < self.rows.len() {
                for (sum, row) in out.rows.iter_mut().zip(&self.rows[i]) {
                    *sum += row;
                }
                near += self.near[i];
                band += self.band[i];
            }
        }
        out.share = near / band;
        out
    }
}

#[derive(Default)]
pub struct Scratch {
    wide_a: Vec<u16>,
    wide_b: Vec<u16>,
    wide_c: Vec<u16>,
    wide_rows: [Vec<u16>; 2],
    root: Vec<u8>,
    stream: Vec<i32>,
    a: Vec<u8>,
    b: Vec<u8>,
    rows: [Vec<u8>; 2],
    long: Vec<i32>,
    long_b: Vec<i32>,
    long_rows: [Vec<i32>; 2],
    codes: Vec<i32>,
    pub mid: Vec<u8>,
    pub out: Vec<u8>,
}

pub struct Sisters {
    low: u64,
    coarse: Coarse,
    quick: Quick,
    fine: Vec<Fine>,
}

impl Sisters {
    pub fn new(low: u64, areas: &[Rect]) -> Self {
        let fine: Vec<Fine> = areas.iter().map(|r| Fine::new(low, *r)).collect();
        let need = fine.iter().map(Fine::need).reduce(|a, b| a.union(&b)).unwrap();
        Sisters { low, coarse: Coarse::new(low, need), quick: Quick::new(low, need), fine }
    }

    pub fn source(&self, area: usize) -> usize {
        let (rect, map) = self.fine[area].trace(self.coarse.rect, &self.quick.sources());
        map[rect.len() / 2] as usize
    }

    pub fn guess(&self, high: u64, wet: Wet, s: &mut Scratch) -> bool {
        self.quick.run(&self.coarse, high, s, wet)
    }

    pub fn begin(&self, high: u64, s: &mut Scratch) {
        self.coarse.run(high, s);
    }

    pub fn shape(&self, area: usize, high: u64, s: &mut Scratch) {
        self.fine[area].shape(self.coarse.rect, high, s);
    }

    pub fn detail(&self, area: usize, s: &mut Scratch) {
        self.fine[area].detail(s);
    }

    pub fn shape_rect(&self, area: usize) -> Rect {
        self.fine[area].zoom8.parent
    }

    pub fn land(&self, area: usize, high: u64, s: &mut Scratch) {
        self.shape(area, high, s);
        self.detail(area, s);
    }

    pub fn full(&self, area: usize, high: u64, s: &mut Scratch) {
        self.land(area, high, s);
        let fine = &self.fine[area];
        let grown = fine.out;
        let ocean = fine.ocean.get_or_init(|| ocean_map(self.low, grown));
        if !s.out.iter().any(|v| *v == 0 || *v == 24) {
            return;
        }
        let copy = s.out.clone();
        let wide = Rect::new(grown.x, grown.z, grown.w, grown.h);
        let mut near = None;
        for z in 0..wide.h {
            for x in 0..wide.w {
                let index = (z * wide.w + x) as usize;
                let k = copy[index];
                if k != 0 && k != 24 {
                    continue;
                }
                let l = ocean[index];
                if l == 44 || l == 10 {
                    let around = near.get_or_insert_with(|| {
                        let single = Sisters::new(self.low, &[grown.grow(8)]);
                        let mut fresh = Scratch::default();
                        single.begin(high, &mut fresh);
                        single.land(0, high, &mut fresh);
                        fresh.out
                    });
                    let outer = grown.grow(8);
                    let coast = (-2..=2).any(|dx| {
                        (-2..=2).any(|dz| {
                            let v = around[outer.index(wide.x + x + dx * 4, wide.z + z + dz * 4)];
                            v != 0 && v != 24
                        })
                    });
                    if coast {
                        s.out[index] = if l == 44 { 45 } else { 46 };
                        continue;
                    }
                }
                s.out[index] = if k == 24 {
                    match l {
                        45 => 48,
                        0 => 24,
                        46 => 49,
                        10 => 50,
                        _ => l,
                    }
                } else {
                    l
                };
            }
        }
    }
}

fn ocean_map(low: u64, out: Rect) -> Vec<u8> {
    let mut zooms = Vec::with_capacity(6);
    let mut rect = out;
    for i in (0..6).rev() {
        let zoom = Zoom::new(low, 2001 + i, rect);
        rect = zoom.parent;
        zooms.push(zoom);
    }
    let noise = Perlin::new(&mut Rng::new(low));
    let mut a = Vec::with_capacity(rect.len());
    for z in rect.z..rect.z + rect.h {
        for x in rect.x..rect.x + rect.w {
            let d = noise.sample(x as f64 / 8.0, z as f64 / 8.0, 0.0, 0.0, 0.0);
            a.push(if d > 0.4 {
                44
            } else if d > 0.2 {
                45
            } else if d < -0.4 {
                10
            } else if d < -0.2 {
                46
            } else {
                0u8
            });
        }
    }
    let mut b = Vec::new();
    let mut rows = [Vec::new(), Vec::new()];
    for zoom in zooms.iter().rev() {
        zoom.run(&a, &mut rows, &mut b, false);
        std::mem::swap(&mut a, &mut b);
    }
    a
}

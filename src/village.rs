use crate::biome::VILLAGES;
use crate::loot::{Haul, Table};
use crate::rng::Rng;
use crate::template::{Bounds, Names, Pos, STEPS, Template, face, opposite, parse, turn};
use crate::terrain::Ground;
use std::collections::VecDeque;
use std::sync::LazyLock;

const DEPTH: u8 = 6;
const NO_POOL: u16 = u16::MAX;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Element {
    Empty,
    Feature,
    House(u16),
}

#[derive(Clone, Copy)]
struct Choice {
    element: Element,
    rigid: bool,
}

struct Pool {
    choices: Vec<Choice>,
    fallback: u16,
    tallest: i32,
    usable: bool,
}

struct Turned {
    bounds: Bounds,
    room: i32,
    jigsaws: Vec<Socket>,
}

#[derive(Clone, Copy)]
struct Socket {
    at: Pos,
    front: u8,
    top: u8,
    rollable: bool,
    pool: u16,
    target: u16,
    name: u16,
}

impl Socket {
    #[inline(always)]
    fn joins(&self, other: &Socket) -> bool {
        self.target == other.name && self.front == opposite(other.front) && (self.rollable || self.top == other.top)
    }
}

pub struct Atlas {
    pub templates: Vec<Template>,
    turned: Vec<[Turned; 4]>,
    pools: Vec<Pool>,
    starts: [u16; 5],
    smiths: Vec<bool>,
    abandoned: Vec<bool>,
}

pub static ATLAS: LazyLock<Atlas> = LazyLock::new(|| {
    let text = include_str!("../data/villages.txt");
    let (mut pool_ids, mut names) = (Names::new(), Names::new());
    let templates = parse(text, &mut pool_ids, &mut names);
    let mut pools: Vec<Pool> = Vec::new();
    let mut current = 0;
    for line in text.lines() {
        let f: Vec<&str> = line.split(' ').collect();
        match f[0] {
            "P" => {
                current = pool_ids.id(f[1]) as usize;
                let fallback = pool_ids.id(f[2]);
                while pools.len() <= current.max(fallback as usize) {
                    pools.push(Pool { choices: Vec::new(), fallback: NO_POOL, tallest: 0, usable: false });
                }
                pools[current].fallback = fallback;
                pools[current].tallest = f[4].parse().unwrap();
                pools[current].usable = f[3] == "empty";
            }
            "E" => {
                let element = match f[1] {
                    "empty" => Element::Empty,
                    "feature" => Element::Feature,
                    _ => Element::House(templates.iter().position(|t| t.name == f[2]).unwrap() as u16),
                };
                let choice = Choice { element, rigid: f[3] == "rigid" };
                for _ in 0..f[4].parse::<i32>().unwrap() {
                    pools[current].choices.push(choice);
                }
                pools[current].usable = true;
            }
            _ => {}
        }
    }
    let mut turned: Vec<[Turned; 4]> = templates
        .iter()
        .map(|t| {
            std::array::from_fn(|r| Turned {
                bounds: Bounds::of(t.size, r as u8, false, (0, 0)),
                room: 0,
                jigsaws: t
                    .jigsaws
                    .iter()
                    .map(|j| Socket {
                        at: turn(j.at, r as u8, false, (0, 0)),
                        front: face(j.front, r as u8),
                        top: face(j.top, r as u8),
                        rollable: j.rollable,
                        pool: j.pool,
                        target: j.target,
                        name: j.name,
                    })
                    .collect(),
            })
        })
        .collect();
    let starts = VILLAGES.map(|v| pool_ids.id(&format!("minecraft:village/{v}/town_centers")));
    let empty = pool_ids.id("minecraft:empty");
    let seed_socket = Socket { at: (0, 0, 0), front: 5, top: 2, rollable: true, pool: empty, target: names.id("minecraft:empty"), name: names.id("minecraft:bottom") };
    turned.push(std::array::from_fn(|_| Turned { bounds: Bounds { x0: 0, y0: 0, z0: 0, x1: 0, y1: 0, z1: 0 }, room: 0, jigsaws: vec![seed_socket] }));
    for shape in turned.iter_mut().flatten() {
        shape.room = headroom(shape, &pools);
    }
    let has = |word: &str| templates.iter().map(|t| t.name.contains(word)).collect::<Vec<bool>>();
    let (smiths, abandoned) = (has("weaponsmith"), has("/zombie/"));
    Atlas { templates, turned, pools, starts, smiths, abandoned }
});

fn headroom(shape: &Turned, pools: &[Pool]) -> i32 {
    if shape.bounds.tall() > 16 {
        return 0;
    }
    let inside = |s: &&Socket| {
        let step = STEPS[s.front as usize];
        shape.bounds.has((s.at.0 + step.0, s.at.1 + step.1, s.at.2 + step.2))
    };
    let tallest = |s: &Socket| {
        let pool = &pools[s.pool as usize];
        pool.tallest.max(pools.get(pool.fallback as usize).map_or(0, |p| p.tallest))
    };
    shape.jigsaws.iter().filter(inside).map(tallest).max().unwrap_or(0)
}

impl Atlas {
    fn slot(&self, element: Element) -> usize {
        match element {
            Element::House(id) => id as usize,
            _ => self.templates.len(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Piece {
    pub element: Element,
    pub at: Pos,
    pub rotation: u8,
    pub bounds: Bounds,
    rigid: bool,
}

struct Space {
    outer: Bounds,
    taken: Vec<Bounds>,
}

struct Task {
    piece: usize,
    space: usize,
    depth: u8,
}

pub struct Village {
    pub pieces: Vec<Piece>,
}

fn sockets(element: Element, rotation: u8, rng: &mut Rng, to: &mut Vec<Socket>) {
    to.clear();
    to.extend_from_slice(&ATLAS.turned[ATLAS.slot(element)][rotation as usize].jigsaws);
    rng.shuffle(to);
}

impl Village {
    pub fn new(seed: u64, cx: i32, cz: i32, kind: u8, ground: &mut Ground) -> Option<Self> {
        Self::grow(seed, cx, cz, kind, ground, false)
    }

    pub fn grow(seed: u64, cx: i32, cz: i32, kind: u8, ground: &mut Ground, smith_only: bool) -> Option<Self> {
        let atlas = &*ATLAS;
        let mut rng = Rng::structure(seed, cx, cz);
        let rotation = rng.int(4) as u8;
        let start = &atlas.pools[atlas.starts[kind as usize] as usize].choices;
        let first = start[rng.int(start.len() as i32) as usize];
        if smith_only && matches!(first.element, Element::House(id) if atlas.abandoned[id as usize]) {
            return None;
        }
        let origin = (cx * 16, 0, cz * 16);
        let flat = atlas.turned[atlas.slot(first.element)][rotation as usize].bounds.shift(origin);
        let (mx, mz) = ((flat.x1 + flat.x0) / 2, (flat.z1 + flat.z0) / 2);
        let height = ground.surface(mx, mz);
        let lift = height - (flat.y0 + 1);
        let start_bounds = flat.shift((0, lift, 0));
        let mut pieces = vec![Piece { element: first.element, at: (origin.0, lift, origin.2), rotation, bounds: start_bounds, rigid: first.rigid }];
        let outer = Bounds { x0: mx - 80, y0: height - 80, z0: mz - 80, x1: mx + 80, y1: height + 80, z1: mz + 80 };
        let mut spaces = vec![Space { outer, taken: vec![start_bounds] }];
        let mut queue = VecDeque::from([Task { piece: 0, space: 0, depth: 0 }]);
        let (mut own, mut theirs) = (Vec::new(), Vec::new());
        let mut list: Vec<Choice> = Vec::new();
        while let Some(task) = queue.pop_front() {
            let parent = pieces[task.piece].clone();
            sockets(parent.element, parent.rotation, &mut rng, &mut own);
            let floor = parent.bounds.y0;
            let mut inner = None;
            for index in 0..own.len() {
                let socket = own[index];
                let at = (socket.at.0 + parent.at.0, socket.at.1 + parent.at.1, socket.at.2 + parent.at.2);
                let step = STEPS[socket.front as usize];
                let next = (at.0 + step.0, at.1 + step.1, at.2 + step.2);
                let rise = at.1 - floor;
                let pool = &atlas.pools[socket.pool as usize];
                if !pool.usable {
                    continue;
                }
                let space = if parent.bounds.has(next) {
                    *inner.get_or_insert_with(|| {
                        spaces.push(Space { outer: parent.bounds, taken: Vec::new() });
                        spaces.len() - 1
                    })
                } else {
                    task.space
                };
                list.clear();
                if task.depth != DEPTH {
                    list.extend_from_slice(&pool.choices);
                    rng.shuffle_full(&mut list);
                }
                let split = list.len();
                list.extend_from_slice(&atlas.pools[pool.fallback as usize].choices);
                rng.shuffle_full(&mut list[split..]);
                let level = if parent.rigid && list.iter().all(|c| c.rigid) {
                    0
                } else if ground.covers(at.0, at.2) {
                    ground.surface(at.0, at.2)
                } else {
                    return None;
                };
                let target = &spaces[space];
                let place = |choice: &Choice, shape: &Turned, other: &Socket| {
                    if !socket.joins(other) {
                        return None;
                    }
                    let base = (next.0 - other.at.0, next.1 - other.at.1, next.2 - other.at.2);
                    let placed = shape.bounds.shift(base);
                    let bottom = if parent.rigid && choice.rigid { floor + rise - other.at.1 + step.1 } else { level - other.at.1 };
                    let up = bottom - placed.y0;
                    let mut body = placed.shift((0, up, 0));
                    if shape.room > 0 {
                        body.y1 = body.y0 + (shape.room + 1).max(body.y1 - body.y0);
                    }
                    let free = body.within(&target.outer) && !target.taken.iter().any(|t| t.meets(&body));
                    free.then_some(((base.0, base.1 + up, base.2), body))
                };
                let mut failed = [0u64; 8];
                let mut chosen = None;
                'choice: for choice in &list {
                    if choice.element == Element::Empty {
                        break;
                    }
                    let slot = atlas.slot(choice.element);
                    let shapes = &atlas.turned[slot];
                    let known = failed[slot >> 6] >> (slot & 63) & 1 == 1;
                    if known || !shapes.iter().any(|shape| shape.jigsaws.iter().any(|other| place(choice, shape, other).is_some())) {
                        failed[slot >> 6] |= 1 << (slot & 63);
                        rng.skip(4 * shapes[0].jigsaws.len().max(1) as u32 - 1);
                        continue;
                    }
                    let mut rotations = [0u8, 1, 2, 3];
                    rng.shuffle(&mut rotations);
                    for turned in rotations {
                        sockets(choice.element, turned, &mut rng, &mut theirs);
                        for other in &theirs {
                            if let Some((spot, body)) = place(choice, &shapes[turned as usize], other) {
                                chosen = Some(Piece { element: choice.element, at: spot, rotation: turned, bounds: body, rigid: choice.rigid });
                                break 'choice;
                            }
                        }
                    }
                }
                let Some(piece) = chosen else { continue };
                spaces[space].taken.push(piece.bounds);
                let done = smith_only && atlas.smiths.get(atlas.slot(piece.element)) == Some(&true);
                pieces.push(piece);
                if done {
                    return Some(Village { pieces });
                }
                if task.depth < DEPTH {
                    queue.push_back(Task { piece: pieces.len() - 1, space, depth: task.depth + 1 });
                }
            }
        }
        (!smith_only).then_some(Village { pieces })
    }

    pub fn abandoned(&self) -> bool {
        self.name(0).contains("/zombie/")
    }

    pub fn name(&self, piece: usize) -> &str {
        match self.pieces[piece].element {
            Element::House(id) => &ATLAS.templates[id as usize].name,
            _ => "feature",
        }
    }

    pub fn has_smith(&self) -> bool {
        (0..self.pieces.len()).any(|i| self.name(i).contains("weaponsmith"))
    }

    pub fn smith_loot(&self, seed: u64) -> Option<Haul> {
        let mut haul = Haul::default();
        let mut found = false;
        for (index, piece) in self.pieces.iter().enumerate() {
            let Element::House(id) = piece.element else { continue };
            for (slot, (at, table)) in ATLAS.templates[id as usize].chests.iter().enumerate() {
                if !table.ends_with("village_weaponsmith") {
                    continue;
                }
                let p = turn(*at, piece.rotation, false, (0, 0));
                let chunk = ((p.0 + piece.at.0) >> 4, (p.2 + piece.at.2) >> 4);
                let before = self.rolls_before(index, slot, chunk)?;
                let mut rng = Rng::feature(seed, chunk.0, chunk.1, 40011);
                rng.skip(before * 2);
                haul.add(Table::Smith, rng.long());
                found = true;
            }
        }
        found.then_some(haul)
    }

    fn rolls_before(&self, piece: usize, slot: usize, chunk: (i32, i32)) -> Option<u32> {
        let mut rolls = 0;
        for (index, other) in self.pieces[..=piece].iter().enumerate() {
            if !other.bounds.touches_chunk(chunk.0, chunk.1) {
                continue;
            }
            let Element::House(id) = other.element else { return None };
            for (i, (at, _)) in ATLAS.templates[id as usize].chests.iter().enumerate() {
                let p = turn(*at, other.rotation, false, (0, 0));
                if (index < piece || i < slot) && ((p.0 + other.at.0) >> 4, (p.2 + other.at.2) >> 4) == chunk {
                    rolls += 1;
                }
            }
        }
        Some(rolls)
    }
}

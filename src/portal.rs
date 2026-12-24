use crate::biome::PortalKind;
use crate::loot::{Haul, OBSIDIAN, Table};
use crate::rng::Rng;
use crate::template::{Bounds, Names, Pos, Template, parse, turn};
use crate::terrain::Ground;
use std::sync::LazyLock;

pub const LOOT_SALT: u64 = 40005;

pub const LOWEST: i32 = 62;
const HEIGHTS: [f32; 22] = [
    0.213, 0.110, 0.053, 0.056, 0.056, 0.040, 0.058, 0.058, 0.066, 0.036, 0.020, 0.021, 0.020, 0.021, 0.016, 0.015, 0.021, 0.020, 0.007, 0.013, 0.010, 0.008,
];

static PORTALS: LazyLock<Vec<Template>> = LazyLock::new(|| parse(include_str!("../data/portals.txt"), &mut Names::new(), &mut Names::new()));

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Placement {
    Surface,
    PartlyBuried,
    SeaFloor,
    Mountain,
    Underground,
}

impl Placement {
    pub fn id(&self) -> &'static str {
        match self {
            Placement::Surface => "ON_LAND_SURFACE",
            Placement::PartlyBuried => "PARTLY_BURIED",
            Placement::SeaFloor => "ON_OCEAN_FLOOR",
            Placement::Mountain => "IN_MOUNTAIN",
            Placement::Underground => "UNDERGROUND",
        }
    }
}

#[derive(Clone)]
pub struct Portal {
    pub template: &'static Template,
    pub rotation: u8,
    pub mirror: bool,
    pub placement: Placement,
    index: usize,
    chunk: (i32, i32),
    rng: Rng,
}

pub fn loot(seed: u64, cx: i32, cz: i32) -> Haul {
    let mut haul = Haul::default();
    haul.add(Table::Portal, Rng::feature(seed, cx, cz, LOOT_SALT).long());
    haul
}

impl Portal {
    pub fn new(seed: u64, cx: i32, cz: i32, kind: PortalKind) -> Self {
        let mut rng = Rng::structure(seed, cx, cz);
        let placement = match kind {
            PortalKind::Desert => Placement::PartlyBuried,
            PortalKind::Jungle => {
                rng.float();
                Placement::Surface
            }
            PortalKind::Swamp | PortalKind::Ocean => Placement::SeaFloor,
            _ => {
                let hidden = rng.float() < 0.5;
                if !hidden {
                    rng.float();
                }
                match (hidden, kind) {
                    (false, _) => Placement::Surface,
                    (true, PortalKind::Mountain) => Placement::Mountain,
                    _ => Placement::Underground,
                }
            }
        };
        let index = if rng.float() < 0.05 { 10 + rng.int(3) } else { rng.int(10) } as usize;
        let rotation = rng.int(4) as u8;
        let mirror = rng.float() >= 0.5;
        Portal { template: &PORTALS[index], rotation, mirror, placement, index, chunk: (cx, cz), rng }
    }

    fn pivot(&self) -> (i32, i32) {
        (self.template.size.0 / 2, self.template.size.2 / 2)
    }

    pub fn bounds(&self) -> Bounds {
        Bounds::of(self.template.size, self.rotation, self.mirror, self.pivot()).shift((self.chunk.0 * 16, 0, self.chunk.1 * 16))
    }

    pub fn height(&self, ground: &mut Ground) -> i32 {
        let bounds = self.bounds();
        let (x, z) = bounds.center();
        let water = self.placement != Placement::SeaFloor;
        let top = if water { ground.surface(x, z) } else { ground.floor(x, z) } - 1;
        let tall = bounds.tall();
        let mut rng = self.rng;
        let start = match self.placement {
            Placement::Mountain => rng.between(70.min(top - tall), top - tall),
            Placement::Underground => rng.between(15.min(top - tall), top - tall),
            Placement::PartlyBuried => top - tall + rng.between(2, 8),
            _ => top,
        };
        let corners = [(bounds.x0, bounds.z0), (bounds.x1, bounds.z0), (bounds.x0, bounds.z1), (bounds.x1, bounds.z1)];
        let mut y = start;
        while y > 15 {
            if corners.iter().filter(|(x, z)| ground.solid(*x, y, *z, water)).count() >= 3 {
                return y;
            }
            y -= 1;
        }
        y
    }

    pub fn is_placed(&self) -> bool {
        self.bounds().touches_chunk(self.chunk.0, self.chunk.1)
    }

    pub fn escapes_netherrack(&self, ground: &mut Ground, y: i32) -> bool {
        let mut buried = |p: Pos| {
            let at = self.world(p, y);
            let top = if self.placement == Placement::SeaFloor { ground.floor(at.0, at.2) } else { ground.surface(at.0, at.2) } - 1;
            (top - at.1, top - y)
        };
        let chest = self.template.chests[0].0;
        let edge = self.frame().map_or(&[][..], |f| &f.edge);
        buried(chest).0 < 0
            && edge.iter().all(|p| {
                let (over, level) = buried(*p);
                over <= 0 || self.template.obsidian.contains(&(p.0, level, p.2))
            })
    }

    fn world(&self, p: Pos, y: i32) -> Pos {
        let at = turn(p, self.rotation, self.mirror, self.pivot());
        (at.0 + self.chunk.0 * 16, at.1 + y, at.2 + self.chunk.1 * 16)
    }

    pub fn odds(&self, haul: &Haul) -> f32 {
        if !self.is_placed() || !self.frame().is_some_and(|f| f.needed <= haul.items[OBSIDIAN] as i32) {
            return 0.0;
        }
        HEIGHTS.iter().enumerate().filter(|(i, _)| self.can_finish(haul, LOWEST + *i as i32)).map(|(_, share)| share).sum()
    }

    fn frame(&self) -> Option<&'static Frame> {
        FRAMES[self.index].as_ref()
    }

    pub fn can_finish(&self, haul: &Haul, y: i32) -> bool {
        self.frame().is_some_and(|frame| {
            frame.needed <= haul.items[OBSIDIAN] as i32
                && frame.edge.iter().all(|p| {
                    let at = self.world(*p, y);
                    block_random(at.0, at.1, at.2).float() >= 0.15
                })
        })
    }
}

struct Frame {
    needed: i32,
    edge: Vec<Pos>,
}

static FRAMES: LazyLock<Vec<Option<Frame>>> = LazyLock::new(|| PORTALS.iter().map(Frame::of).collect());

impl Frame {
    fn of(t: &Template) -> Option<Self> {
        let all = || t.obsidian.iter().chain(&t.crying);
        let most = |axis: fn(&Pos) -> i32| {
            let mut counts = [0i32; 32];
            all().for_each(|p| counts[axis(p) as usize] += 1);
            (0..32).max_by_key(|i| (counts[*i], -(*i as i32))).map(|i| (counts[i], i as i32)).unwrap()
        };
        let (by_x, by_z) = (most(|p| p.0), most(|p| p.2));
        let along_x = by_z.0 >= by_x.0;
        let plane = if along_x { by_z.1 } else { by_x.1 };
        let flat = |p: &Pos| if along_x { (p.2, p.0, p.1) } else { (p.0, p.2, p.1) };
        let cells: Vec<(i32, i32)> = all().map(flat).filter(|c| c.0 == plane).map(|c| (c.1, c.2)).collect();
        let (u0, u1) = (cells.iter().map(|c| c.0).min()?, cells.iter().map(|c| c.0).max()?);
        let (v0, v1) = (cells.iter().map(|c| c.1).min()?, cells.iter().map(|c| c.1).max()?);
        if u1 - u0 < 3 || v1 - v0 < 4 {
            return None;
        }
        let on_edge = |p: &&Pos| {
            let (depth, u, v) = flat(p);
            depth == plane && (u == u0 || u == u1) != (v == v0 || v == v1)
        };
        if t.crying.iter().any(|p| on_edge(&p)) {
            return None;
        }
        let edge: Vec<Pos> = t.obsidian.iter().filter(on_edge).copied().collect();
        Some(Frame { needed: 2 * (u1 - u0 - 1) + 2 * (v1 - v0 - 1) - edge.len() as i32, edge })
    }
}

fn block_random(x: i32, y: i32, z: i32) -> Rng {
    let l = x.wrapping_mul(3129871) as i64 ^ (z as i64).wrapping_mul(116129781) ^ y as i64;
    let l = l.wrapping_mul(l).wrapping_mul(42317861).wrapping_add(l.wrapping_mul(11));
    Rng::new((l >> 16) as u64)
}

use crate::biome::BASALT_DELTAS;
use crate::noise::{Perlin, wrap};
use crate::rng::Rng;
use std::cell::OnceCell;

struct Pair {
    near: Perlin,
    far: Perlin,
}

struct Climate {
    first: Pair,
    second: Pair,
}

const FACTOR: f64 = 0.16666666666666666 / (0.1 * (1.0 + 1.0 / 2.0));
const SPREAD: f64 = 1.0181268882175227;
const BASALT_BELOW: f32 = -0.28;
const POINTS: [(f32, f32, f32, u8); 5] = [(0.0, 0.0, 0.0, 8), (0.0, -0.5, 0.0, 170), (0.4, 0.0, 0.0, 171), (0.0, 0.5, 0.375, 172), (-0.5, 0.0, 0.175, 173)];

impl Pair {
    fn new(rng: &mut Rng) -> Self {
        rng.skip(262 * 6);
        Pair { near: Perlin::new(rng), far: Perlin::new(rng) }
    }

    fn sample(&self, x: f64, z: f64) -> f64 {
        let value = 1.0 / 3.0;
        self.near.sample(wrap(x / 64.0), 0.0, wrap(z / 64.0), 0.0, 0.0) * value + self.far.sample(wrap(x / 128.0), 0.0, wrap(z / 128.0), 0.0, 0.0) * (value * 2.0)
    }
}

impl Climate {
    fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        Climate { first: Pair::new(&mut rng), second: Pair::new(&mut rng) }
    }

    fn sample(&self, x: i32, z: i32) -> f32 {
        let (x, z) = (x as f64, z as f64);
        ((self.first.sample(x, z) + self.second.sample(x * SPREAD, z * SPREAD)) * FACTOR) as f32
    }
}

pub struct NetherBiomes {
    seed: u64,
    temperature: Climate,
    humidity: OnceCell<Climate>,
}

impl NetherBiomes {
    pub fn new(seed: u64) -> Self {
        NetherBiomes { seed, temperature: Climate::new(seed), humidity: OnceCell::new() }
    }

    pub fn at(&self, x: i32, z: i32) -> u8 {
        let t = self.temperature.sample(x, z);
        let h = self.humidity.get_or_init(|| Climate::new(self.seed.wrapping_add(1))).sample(x, z);
        let mut best = f32::MAX;
        let mut found = 8;
        for (pt, ph, offset, id) in POINTS {
            let fitness = (pt - t) * (pt - t) + (ph - h) * (ph - h) + offset * offset;
            if fitness < best {
                best = fitness;
                found = id;
            }
        }
        found
    }

    pub fn is_basalt(&self, x: i32, z: i32) -> bool {
        self.temperature.sample(x, z) < BASALT_BELOW && self.at(x, z) == BASALT_DELTAS
    }

    pub fn at_chunk(&self, x: i32, z: i32) -> u8 {
        self.at(x * 4 + 2, z * 4 + 2)
    }
}

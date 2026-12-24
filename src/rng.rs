pub const MULT: u64 = 0x5DEECE66D;
pub const ADD: u64 = 0xB;
pub const MASK: u64 = (1 << 48) - 1;
pub const INVERSE: u64 = 0xDFE05BCB1365;
pub const REGION_X: u64 = 341873128712;
pub const REGION_Z: u64 = 132897987541;

#[derive(Clone, Copy)]
pub struct Rng(pub u64);

impl Rng {
    #[inline(always)]
    pub fn new(seed: u64) -> Self {
        Rng((seed ^ MULT) & MASK)
    }

    #[inline(always)]
    pub fn next(&mut self, bits: u32) -> i32 {
        self.0 = step(self.0);
        (self.0 >> (48 - bits)) as u32 as i32
    }

    #[inline(always)]
    pub fn int(&mut self, bound: i32) -> i32 {
        if bound & bound.wrapping_neg() == bound {
            return ((bound as i64 * self.next(31) as i64) >> 31) as i32;
        }
        loop {
            let bits = self.next(31);
            let value = bits % bound;
            if bits.wrapping_sub(value).wrapping_add(bound - 1) >= 0 {
                return value;
            }
        }
    }

    #[inline(always)]
    pub fn between(&mut self, low: i32, high: i32) -> i32 {
        if low >= high { low } else { self.int(high - low + 1) + low }
    }

    #[inline(always)]
    pub fn float(&mut self) -> f32 {
        self.next(24) as f32 / (1 << 24) as f32
    }

    #[inline(always)]
    pub fn double(&mut self) -> f64 {
        let high = (self.next(26) as i64) << 27;
        (high + self.next(27) as i64) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    #[inline(always)]
    pub fn long(&mut self) -> i64 {
        let high = (self.next(32) as i64) << 32;
        high.wrapping_add(self.next(32) as i64)
    }

    #[inline(always)]
    pub fn skip(&mut self, count: u32) {
        let (times, plus) = jump(count);
        self.0 = self.0.wrapping_mul(times).wrapping_add(plus) & MASK;
    }

    pub fn shuffle<T>(&mut self, list: &mut [T]) {
        for i in (1..list.len()).rev() {
            let other = self.int(i as i32 + 1) as usize;
            list.swap(i, other);
        }
    }

    pub fn shuffle_full<T>(&mut self, list: &mut [T]) {
        for i in (0..list.len()).rev() {
            let other = self.int(i as i32 + 1) as usize;
            list.swap(i, other);
        }
    }

    #[inline(always)]
    pub fn region(seed: u64, x: i32, z: i32, salt: u64) -> Self {
        Rng::new(seed.wrapping_add(region_offset(x, z, salt)))
    }

    pub fn structure(seed: u64, chunk_x: i32, chunk_z: i32) -> Self {
        let mut rng = Rng::new(seed);
        let a = rng.long();
        let b = rng.long();
        Rng::new((chunk_x as i64).wrapping_mul(a) as u64 ^ (chunk_z as i64).wrapping_mul(b) as u64 ^ seed)
    }

    pub fn feature(seed: u64, chunk_x: i32, chunk_z: i32, salt: u64) -> Self {
        let mut rng = Rng::new(seed);
        let a = rng.long() | 1;
        let b = rng.long() | 1;
        let x = (chunk_x as i64 * 16).wrapping_mul(a);
        let z = (chunk_z as i64 * 16).wrapping_mul(b);
        Rng::new((x.wrapping_add(z) as u64 ^ seed).wrapping_add(salt))
    }
}

#[inline(always)]
pub fn step(state: u64) -> u64 {
    state.wrapping_mul(MULT).wrapping_add(ADD) & MASK
}

pub const fn jump(count: u32) -> (u64, u64) {
    let (mut times, mut plus) = (1u64, 0u64);
    let (mut square, mut carry) = (MULT, ADD);
    let mut left = count;
    while left > 0 {
        if left & 1 == 1 {
            times = times.wrapping_mul(square);
            plus = plus.wrapping_mul(square).wrapping_add(carry);
        }
        carry = square.wrapping_add(1).wrapping_mul(carry);
        square = square.wrapping_mul(square);
        left >>= 1;
    }
    (times & MASK, plus & MASK)
}

#[inline(always)]
pub fn back(state: u64) -> u64 {
    state.wrapping_sub(ADD).wrapping_mul(INVERSE) & MASK
}

#[inline(always)]
pub fn region_offset(x: i32, z: i32, salt: u64) -> u64 {
    (x as i64 as u64).wrapping_mul(REGION_X).wrapping_add((z as i64 as u64).wrapping_mul(REGION_Z)).wrapping_add(salt)
}

pub fn split_mix(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E3779B97F4A7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
    z ^ (z >> 31)
}

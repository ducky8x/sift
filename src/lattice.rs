use crate::rng::{ADD, MASK, MULT, back, region_offset};

const LOW_BITS: u32 = 17;
const LOW_MASK: u64 = (1 << LOW_BITS) - 1;
const TOP: u64 = 1 << 31;
const TOP_MASK: u64 = TOP - 1;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Grid {
    pub spacing: i32,
    pub span: i32,
    pub salt: u64,
}

impl Grid {
    pub fn offset(&self, rx: i32, rz: i32) -> u64 {
        region_offset(rx, rz, self.salt)
    }

    #[inline(always)]
    pub fn place(&self, seed: u64, offset: u64) -> (i32, i32, u64) {
        let first = crate::rng::step((seed.wrapping_add(offset) & MASK) ^ MULT);
        let second = crate::rng::step(first);
        (((first >> 17) as u32 % self.span as u32) as i32, ((second >> 17) as u32 % self.span as u32) as i32, second)
    }

    pub fn chunk(&self, seed: u64, rx: i32, rz: i32) -> (i32, i32, u64) {
        let (x, z, state) = self.place(seed, self.offset(rx, rz));
        (rx * self.spacing + x, rz * self.spacing + z, state)
    }
}

#[derive(Clone, Copy)]
pub struct Walker {
    span: u64,
    shift: u32,
    room: u64,
    range: u64,
    odd_inverse: u64,
    multiplier_inverse: u64,
    up: (u64, u64),
    down: (u64, u64),
}

pub struct Walk {
    walker: Walker,
    base: u64,
    low: u64,
    offset: u64,
    u: u64,
    v: u64,
}

fn odd_inverse(value: u64) -> u64 {
    let mut x = value;
    for _ in 0..6 {
        x = x.wrapping_mul(2u64.wrapping_sub(value.wrapping_mul(x)));
    }
    x
}

impl Walker {
    pub fn new(span: i32) -> Self {
        let span = span as u64;
        let shift = span.trailing_zeros();
        let room = TOP >> shift;
        let range = TOP / span;
        let (mut up, mut down) = ((0, 0), (0, 0));
        let mut d = 0;
        while up.0 == 0 || down.0 == 0 {
            d += 1;
            let forward = MULT.wrapping_mul(d) % room;
            if up.0 == 0 && forward < range {
                up = (d, forward);
            }
            if down.0 == 0 && room - forward < range {
                down = (d, room - forward);
            }
        }
        Walker { span, shift, room, range, odd_inverse: odd_inverse(span >> shift) % room, multiplier_inverse: odd_inverse(MULT) % room, up, down }
    }

    pub fn start(&self, x: i32, z: i32, low: u64, offset: u64, mut random: impl FnMut() -> u64) -> Option<Walk> {
        let low = low & LOW_MASK;
        let carry = (low * MULT + ADD) >> LOW_BITS;
        let gap = MULT.wrapping_mul(x as u64).wrapping_add(carry).wrapping_sub(z as u64);
        if gap & ((1 << self.shift) - 1) != 0 {
            return None;
        }
        let shift = ((gap & TOP_MASK) >> self.shift).wrapping_mul(self.odd_inverse) & (self.room - 1);
        loop {
            let v = random() % self.range;
            let u = v.wrapping_sub(shift).wrapping_mul(self.multiplier_inverse) & (self.room - 1);
            if u < self.range {
                return Some(Walk { walker: *self, base: x as u64, low, offset, u, v });
            }
        }
    }
}

impl Walk {
    #[inline(always)]
    pub fn first_state(&self) -> u64 {
        ((self.base + self.walker.span * self.u) << LOW_BITS) | self.low
    }

    #[inline(always)]
    pub fn seed(&self, first: u64) -> u64 {
        (back(first) ^ MULT).wrapping_sub(self.offset) & MASK
    }

    #[inline(always)]
    pub fn advance(&mut self) {
        let w = &self.walker;
        let up = self.v + w.up.1 < w.range;
        let down = self.v >= w.down.1;
        let (skip_up, skip_down) = (!down | up, !up);
        self.u += if skip_up { w.up.0 } else { 0 } + if skip_down { w.down.0 } else { 0 };
        self.v = (self.v + if skip_up { w.up.1 } else { 0 }).wrapping_sub(if skip_down { w.down.1 } else { 0 });
    }

    #[inline(always)]
    pub fn done(&self) -> bool {
        self.u >= self.walker.range
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::{split_mix, step};

    #[test]
    fn walk_visits_every_hit_and_nothing_else() {
        for span in [20, 23, 24, 25] {
            let walker = Walker::new(span);
            let mut state = 7;
            let mut checked = 0;
            while checked < 6 {
                let low = split_mix(&mut state) & LOW_MASK;
                let (x, z) = ((split_mix(&mut state) % span as u64) as i32, (split_mix(&mut state) % span as u64) as i32);
                let Some(mut walk) = walker.start(x, z, low, 12345, || split_mix(&mut state)) else { continue };
                checked += 1;
                let grid = Grid { spacing: 40, span, salt: 12345 };
                let begin = walk.u;
                let end = (begin + 200_000).min(walker.range);
                let mut expected = Vec::new();
                for u in begin..end {
                    let first = ((x as u64 + span as u64 * u) << LOW_BITS) | low;
                    if (step(first) >> 17) % span as u64 == z as u64 {
                        expected.push(first);
                    }
                }
                let mut got = Vec::new();
                while walk.u < end {
                    let first = walk.first_state();
                    let seed = walk.seed(first);
                    let (gx, gz, _) = grid.place(seed, 12345);
                    assert_eq!((gx, gz), (x, z));
                    got.push(first);
                    walk.advance();
                }
                assert_eq!(got, expected);
                assert!(got.len() > 1000);
            }
        }
    }
}

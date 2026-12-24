use crate::biome::is_spawnable;
use crate::layers::Rect;
use crate::rng::{Rng, jump, step};
use std::sync::LazyLock;

pub const SIDE: i32 = 129;
const CELLS: usize = (SIDE * SIDE) as usize;
pub const AREA: Rect = Rect { x: -64, z: -64, w: SIDE, h: SIDE };

const LAND: [f32; 20] = [0.075, 0.094, 0.068, 0.062, 0.060, 0.055, 0.050, 0.050, 0.046, 0.042, 0.034, 0.035, 0.031, 0.032, 0.024, 0.024, 0.018, 0.018, 0.010, 0.004];
const SHARE: f32 = 0.963;

pub struct SpawnPicks {
    picks: Vec<u32>,
}

const LANES: usize = 16;
const HALF: u32 = (1 << 24) - 1;

#[cfg(not(target_arch = "aarch64"))]
#[inline(always)]
fn leap(low: &mut [u32; LANES], high: &mut [u32; LANES], times_low: u32, times_high: u32, plus: u64) {
    for i in 0..LANES {
        let wide = low[i] as u64 * times_low as u64 + plus;
        let carry = (wide >> 24) as u32;
        high[i] = carry.wrapping_add(low[i].wrapping_mul(times_high)).wrapping_add(high[i].wrapping_mul(times_low)) & HALF;
        low[i] = wide as u32 & HALF;
    }
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
fn leap(low: &mut [u32; LANES], high: &mut [u32; LANES], times_low: u32, times_high: u32, plus: u64) {
    use std::arch::aarch64::*;
    for (low, high) in low.as_chunks_mut::<4>().0.iter_mut().zip(high.as_chunks_mut::<4>().0) {
        unsafe {
            let (l, h) = (vld1q_u32(low.as_ptr()), vld1q_u32(high.as_ptr()));
            let (plus, half) = (vdupq_n_u64(plus), vdupq_n_u32(HALF));
            let front = vmlal_n_u32(plus, vget_low_u32(l), times_low);
            let rear = vmlal_high_n_u32(plus, l, times_low);
            let carry = vcombine_u32(vshrn_n_u64::<24>(front), vshrn_n_u64::<24>(rear));
            let upper = vmlaq_n_u32(vmlaq_n_u32(carry, l, times_high), h, times_low);
            vst1q_u32(high.as_mut_ptr(), vandq_u32(upper, half));
            vst1q_u32(low.as_mut_ptr(), vandq_u32(vuzp1q_u32(vreinterpretq_u32_u64(front), vreinterpretq_u32_u64(rear)), half));
        }
    }
}

struct Divisors {
    inverse: Vec<u32>,
    limit: Vec<u32>,
    turn: Vec<u32>,
}

static DIVISORS: LazyLock<Divisors> = LazyLock::new(|| {
    let mut all = Divisors { inverse: Vec::new(), limit: Vec::new(), turn: Vec::new() };
    for k in 1..CELLS as u32 {
        let divisor = k + 1;
        if divisor.is_power_of_two() {
            all.inverse.push(1);
            all.limit.push((1 << 31) / divisor - 1);
            all.turn.push(0);
            continue;
        }
        let turn = divisor.trailing_zeros();
        let odd = divisor >> turn;
        let mut inverse = odd;
        for _ in 0..5 {
            inverse = inverse.wrapping_mul(2u32.wrapping_sub(odd.wrapping_mul(inverse)));
        }
        all.inverse.push(inverse);
        all.limit.push(u32::MAX / divisor);
        all.turn.push(turn);
    }
    all
});

impl SpawnPicks {
    pub fn new(seed: u64) -> Self {
        Self::quick(seed).unwrap_or_else(|| Self::careful(seed))
    }

    fn careful(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let mut picks = vec![0];
        for k in 1..CELLS as u32 {
            if rng.int(k as i32 + 1) == 0 {
                picks.push(k);
            }
        }
        SpawnPicks { picks }
    }

    fn quick(seed: u64) -> Option<Self> {
        const LEAP: (u64, u64) = jump(LANES as u32);
        let table = &*DIVISORS;
        let mut state = Rng::new(seed).0;
        let (mut low, mut high) = ([0u32; LANES], [0u32; LANES]);
        for (low, high) in low.iter_mut().zip(&mut high) {
            state = step(state);
            (*low, *high) = (state as u32 & HALF, (state >> 24) as u32);
        }
        let (times_low, times_high) = (LEAP.0 as u32 & HALF, (LEAP.0 >> 24) as u32);
        let mut picks = Vec::with_capacity(24);
        picks.push(0);
        let blocks = table.inverse.as_chunks::<LANES>().0.iter().zip(table.limit.as_chunks::<LANES>().0).zip(table.turn.as_chunks::<LANES>().0);
        for (block, ((inverse, limit), turn)) in blocks.enumerate() {
            let first = (block * LANES) as u32;
            let mut hits = [0u32; LANES];
            let mut any = 0u32;
            for i in 0..LANES {
                let bits = (high[i] << 7) | (low[i] >> 17);
                let product = bits.wrapping_mul(inverse[i]);
                let turned = (product >> turn[i]) | (product << ((32 - turn[i]) & 31));
                hits[i] = (turned <= limit[i]) as u32 | (((bits + first + LANES as u32 + 1) >> 31) << 1);
                any |= hits[i];
            }
            if any != 0 {
                if any & 2 != 0 {
                    return None;
                }
                for (i, hit) in hits.iter().enumerate() {
                    if *hit == 1 {
                        picks.push(first + i as u32 + 1);
                    }
                }
            }
            leap(&mut low, &mut high, times_low, times_high, LEAP.1);
        }
        Some(SpawnPicks { picks })
    }

    pub fn odds(&self, z: i32, range: i32) -> f32 {
        let range = range as f32;
        let spread = 60.0f32.powi(2) + range * range / 4.0;
        let peak = Self::best_odds(range);
        let mut sum = 0.0;
        for (i, weight) in LAND.iter().enumerate() {
            let total = (i as f32 + 0.5) * (SIDE * SIDE) as f32 / LAND.len() as f32;
            let row = self.pick(total as u32) as f32 / total * 512.0 - 256.0;
            sum += weight * (-(row - z as f32).powi(2) / (2.0 * spread)).exp();
        }
        sum * peak
    }

    pub fn best_odds(range: f32) -> f32 {
        let spread = 60.0f32.powi(2) + range * range / 4.0;
        range * range / (spread.sqrt() * 512.0)
    }

    fn pick(&self, total: u32) -> u32 {
        self.picks[self.picks.partition_point(|k| *k < total) - 1]
    }

    pub fn estimate(&self, shape: &[u8], rect: Rect) -> Option<i32> {
        self.row(&std::array::from_fn(|row| {
            let from = rect.index(-16, row as i32 - 16);
            shape[from..from + 32].iter().map(|id| is_spawnable(*id) as u32).sum::<u32>() as f32
        }))
    }

    pub fn row(&self, rows: &[f32; 32]) -> Option<i32> {
        let total: f32 = rows.iter().sum();
        if total == 0.0 {
            return None;
        }
        let scale = 16.0 * SHARE;
        let mut left = self.pick(((total * scale) as u32).max(1)) as f32 / scale;
        for (row, count) in rows.iter().enumerate() {
            if left < *count {
                return Some((row as i32 - 16) * 16 + (left / *count * 16.0) as i32);
            }
            left -= *count;
        }
        Some(255)
    }

    pub fn chunk(&self, biomes: &[u8]) -> Option<(i32, i32)> {
        let side = SIDE as usize;
        let mut rows = [0u32; SIDE as usize];
        let mut total = 0;
        for (row, count) in rows.iter_mut().enumerate() {
            let mut sum = 0u8;
            for id in &biomes[row * side..row * side + side] {
                sum += is_spawnable(*id) as u8;
            }
            *count = sum as u32;
            total += *count;
        }
        if total == 0 {
            return None;
        }
        let mut left = self.pick(total);
        for (row, count) in rows.iter().enumerate() {
            if left >= *count {
                left -= count;
                continue;
            }
            for (x, id) in biomes[row * side..row * side + side].iter().enumerate() {
                if is_spawnable(*id) {
                    if left == 0 {
                        return Some(((AREA.x + x as i32) >> 2, (AREA.z + row as i32) >> 2));
                    }
                    left -= 1;
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::split_mix;

    #[test]
    fn quick_picks_agree_with_careful_ones() {
        let mut random = 3;
        let mut fallbacks = 0;
        for _ in 0..4000 {
            let seed = split_mix(&mut random);
            match SpawnPicks::quick(seed) {
                Some(quick) => assert_eq!(quick.picks, SpawnPicks::careful(seed).picks),
                None => fallbacks += 1,
            }
        }
        assert!(fallbacks < 600, "{fallbacks}");
    }
}

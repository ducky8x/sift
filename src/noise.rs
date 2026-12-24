use crate::rng::Rng;

const GRADIENTS: [[f64; 3]; 16] = [
    [1.0, 1.0, 0.0],
    [-1.0, 1.0, 0.0],
    [1.0, -1.0, 0.0],
    [-1.0, -1.0, 0.0],
    [1.0, 0.0, 1.0],
    [-1.0, 0.0, 1.0],
    [1.0, 0.0, -1.0],
    [-1.0, 0.0, -1.0],
    [0.0, 1.0, 1.0],
    [0.0, -1.0, 1.0],
    [0.0, 1.0, -1.0],
    [0.0, -1.0, -1.0],
    [1.0, 1.0, 0.0],
    [0.0, -1.0, 1.0],
    [-1.0, 1.0, 0.0],
    [0.0, -1.0, -1.0],
];

#[derive(Clone)]
pub struct Perlin {
    table: [u8; 256],
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

#[inline(always)]
fn lerp(t: f64, a: f64, b: f64) -> f64 {
    a + t * (b - a)
}

#[inline(always)]
fn smooth(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

#[inline(always)]
pub fn wrap(value: f64) -> f64 {
    value - (value / 3.3554432E7 + 0.5).floor() * 3.3554432E7
}

pub fn lerp3(tx: f64, ty: f64, tz: f64, v: [f64; 8]) -> f64 {
    lerp(tz, lerp(ty, lerp(tx, v[0], v[1]), lerp(tx, v[2], v[3])), lerp(ty, lerp(tx, v[4], v[5]), lerp(tx, v[6], v[7])))
}

impl Perlin {
    pub fn new(rng: &mut Rng) -> Self {
        let x = rng.double() * 256.0;
        let y = rng.double() * 256.0;
        let z = rng.double() * 256.0;
        let mut table: [u8; 256] = std::array::from_fn(|i| i as u8);
        for i in 0..256 {
            let j = rng.int(256 - i as i32) as usize;
            table.swap(i, i + j);
        }
        Perlin { table, x, y, z }
    }

    #[inline(always)]
    fn at(&self, index: i32) -> i32 {
        self.table[(index & 255) as usize] as i32
    }

    #[inline(always)]
    fn gradient(&self, index: i32, x: f64, y: f64, z: f64) -> f64 {
        let g = &GRADIENTS[(self.at(index) & 15) as usize];
        g[0] * x + g[1] * y + g[2] * z
    }

    #[inline(always)]
    pub fn sample(&self, x: f64, y: f64, z: f64, scale: f64, limit: f64) -> f64 {
        let (x, y, z) = (x + self.x, y + self.y, z + self.z);
        let (fx, fy, fz) = (x.floor(), y.floor(), z.floor());
        let (ix, iy, iz) = (fx as i32, fy as i32, fz as i32);
        let (dx, dy, dz) = (x - fx, y - fy, z - fz);
        let shift = if scale != 0.0 { (limit.min(dy) / scale).floor() * scale } else { 0.0 };
        let (tx, ty, tz) = (smooth(dx), smooth(dy), smooth(dz));
        let dy = dy - shift;
        let a = self.at(ix) + iy;
        let aa = self.at(a) + iz;
        let ab = self.at(a + 1) + iz;
        let b = self.at(ix + 1) + iy;
        let ba = self.at(b) + iz;
        let bb = self.at(b + 1) + iz;
        lerp3(tx, ty, tz, [
            self.gradient(aa, dx, dy, dz),
            self.gradient(ba, dx - 1.0, dy, dz),
            self.gradient(ab, dx, dy - 1.0, dz),
            self.gradient(bb, dx - 1.0, dy - 1.0, dz),
            self.gradient(aa + 1, dx, dy, dz - 1.0),
            self.gradient(ba + 1, dx - 1.0, dy, dz - 1.0),
            self.gradient(ab + 1, dx, dy - 1.0, dz - 1.0),
            self.gradient(bb + 1, dx - 1.0, dy - 1.0, dz - 1.0),
        ])
    }
}

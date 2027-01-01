//! Repeatable randomness: the same words always give the same map.

pub fn hash(words: &str) -> u32 {
    words.bytes().fold(2_166_136_261, |h, b| (h ^ u32::from(b)).wrapping_mul(16_777_619))
}

pub struct Rng(u32);

impl Rng {
    pub fn new(words: &str) -> Rng {
        Rng(hash(words))
    }

    /// The next number from 0 up to 1.
    pub fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6D2B_79F5);
        let a = self.0;
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        ((t ^ (t >> 14)) >> 8) as f32 / 16_777_216.0
    }

    pub fn range(&mut self, low: f32, high: f32) -> f32 {
        low + self.f() * (high - low)
    }

    pub fn pick<'a, T>(&mut self, of: &'a [T]) -> &'a T {
        &of[((self.f() * of.len() as f32) as usize).min(of.len() - 1)]
    }
}

/// A number from 0 up to 1 for a point on a grid.
pub fn cell(a: i32, b: i32, salt: u32) -> f32 {
    let mut h = (a as u32).wrapping_mul(0x8da6_b343) ^ (b as u32).wrapping_mul(0xd816_3841) ^ salt.wrapping_mul(0xcb1a_b31f);
    h = (h ^ (h >> 13)).wrapping_mul(0x5bd1_e995);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    ((h ^ (h >> 16)) >> 8) as f32 / 16_777_216.0
}

/// Smooth noise from 0 to 1.
pub fn noise(x: f32, y: f32, salt: u32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let s = |a: f32| a * a * (3.0 - 2.0 * a);
    let (f, g) = (s(x - i), s(y - j));
    let (i, j) = (i as i32, j as i32);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    mix(
        mix(cell(i, j, salt), cell(i + 1, j, salt), f),
        mix(cell(i, j + 1, salt), cell(i + 1, j + 1, salt), f),
        g,
    )
}

/// Noise with finer detail on top.
pub fn hills(x: f32, y: f32, salt: u32) -> f32 {
    noise(x, y, salt) * 0.6 + noise(x * 2.1, y * 2.1, salt + 7) * 0.28 + noise(x * 4.3, y * 4.3, salt + 13) * 0.12
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_in_range_and_repeats() {
        let (mut a, mut b) = (Rng::new("x"), Rng::new("x"));
        let mut sum = 0.0;
        for i in 0..1000 {
            let n = a.f();
            assert!((0.0..1.0).contains(&n));
            assert_eq!(n, b.f());
            assert!((0.0..1.0).contains(&cell(i, -i, 3)));
            sum += n;
        }
        assert!((450.0..550.0).contains(&sum));
    }
}

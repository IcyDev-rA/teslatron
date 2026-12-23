/// Fast deterministic PRNG (Mulberry32) with zero OS/getrandom WASM dependencies.
#[derive(Debug, Clone)]
pub struct Rng {
    state: u32,
}

impl Rng {
    pub fn from_seed(seed: u32) -> Self {
        Self {
            state: if seed == 0 { 0x9e37_79b9 } else { seed },
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn from_entropy() -> Self {
        let f = js_sys::Math::random();
        let seed = (f * (u32::MAX as f64)) as u32 ^ 0xa5a5_1337;
        Self::from_seed(seed)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn from_entropy() -> Self {
        use std::time::{SystemTime, UNIX_EPOCH};
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(1337);
        Self::from_seed(nanos ^ 0x517c_c1b7)
    }

    pub fn next_u32(&mut self) -> u32 {
        self.state = self.state.wrapping_add(0x6d2b_79f5);
        let mut t = self.state;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        t ^ (t >> 14)
    }

    pub fn next_f64(&mut self) -> f64 {
        (self.next_u32() as f64) / (4294967296.0)
    }

    pub fn gen_range(&mut self, max: usize) -> usize {
        if max <= 1 {
            return 0;
        }
        (self.next_u32() as usize) % max
    }

    pub fn shuffle<T>(&mut self, slice: &mut [T]) {
        for i in (1..slice.len()).rev() {
            let j = self.gen_range(i + 1);
            slice.swap(i, j);
        }
    }
}

pub fn hash2d(x: i32, y: i32, seed: i32) -> f64 {
    let mut n = x
        .wrapping_mul(374_761_393)
        .wrapping_add(y.wrapping_mul(668_265_263))
        .wrapping_add(seed.wrapping_mul(1_442_695_041));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    let u = (n ^ (n >> 16)) as u32;
    (u as f64) / 4294967295.0
}

//! FSRS-6 memory model (works with FSRS-5 parameters too).
//! Reference: https://github.com/open-spaced-repetition/fsrs4anki/wiki/The-Algorithm

pub const DEFAULT_PARAMS: [f32; 21] = [
    0.212, 1.2931, 2.3065, 8.2956, 6.4133, 0.8334, 3.0194, 0.001, 1.8722, 0.1666, 0.796, 1.4835,
    0.0614, 0.2629, 1.6483, 0.6014, 1.8729, 0.5425, 0.0912, 0.0658, 0.1542,
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MemoryState {
    pub stability: f32,
    pub difficulty: f32,
}

#[derive(Debug, Clone)]
pub struct Fsrs {
    w: [f32; 21],
}

impl Default for Fsrs {
    fn default() -> Self {
        Fsrs { w: DEFAULT_PARAMS }
    }
}

impl Fsrs {
    /// Accepts 21 (FSRS-6), 19 (FSRS-5) or 17 (FSRS-4.5) params; anything else → defaults.
    pub fn new(params: &[f32]) -> Self {
        let mut w = DEFAULT_PARAMS;
        match params.len() {
            21 => w.copy_from_slice(params),
            19 | 17 => {
                w[..params.len()].copy_from_slice(params);
                if params.len() == 17 {
                    w[17] = 0.0;
                    w[18] = 0.0;
                }
                w[19] = 0.0;
                w[20] = 0.5;
            }
            _ => {}
        }
        if w[20] <= 0.0 {
            w[20] = 0.5;
        }
        Fsrs { w }
    }

    fn decay(&self) -> f32 {
        self.w[20]
    }
    fn factor(&self) -> f32 {
        0.9f32.powf(-1.0 / self.decay()) - 1.0
    }

    pub fn retrievability(&self, elapsed_days: f32, stability: f32) -> f32 {
        (1.0 + self.factor() * elapsed_days.max(0.0) / stability.max(0.001)).powf(-self.decay())
    }

    /// Days until retrievability drops to `desired`.
    pub fn interval(&self, stability: f32, desired: f32) -> f32 {
        stability / self.factor() * (desired.clamp(0.7, 0.99).powf(-1.0 / self.decay()) - 1.0)
    }

    fn init_difficulty(&self, rating: u8) -> f32 {
        self.w[4] - (self.w[5] * (rating as f32 - 1.0)).exp() + 1.0
    }

    pub fn initial_state(&self, rating: u8) -> MemoryState {
        MemoryState {
            stability: self.w[(rating.clamp(1, 4) - 1) as usize].max(0.001),
            difficulty: self.init_difficulty(rating).clamp(1.0, 10.0),
        }
    }

    fn next_difficulty(&self, d: f32, rating: u8) -> f32 {
        let delta = -self.w[6] * (rating as f32 - 3.0);
        let d1 = d + delta * (10.0 - d) / 9.0;
        let target = self.init_difficulty(4);
        (self.w[7] * target + (1.0 - self.w[7]) * d1).clamp(1.0, 10.0)
    }

    /// Next memory state after a review with `rating` (1..=4) given the elapsed days.
    pub fn next_state(&self, prev: Option<MemoryState>, elapsed_days: f32, rating: u8) -> MemoryState {
        let Some(MemoryState { stability: s, difficulty: d }) = prev else {
            return self.initial_state(rating);
        };
        let w = &self.w;
        let new_d = self.next_difficulty(d, rating);
        let new_s = if elapsed_days < 1.0 {
            // same-day review
            let mut s2 = s * (w[17] * (rating as f32 - 3.0 + w[18])).exp() * s.powf(-w[19]);
            if rating >= 3 {
                s2 = s2.max(s);
            }
            s2
        } else {
            let r = self.retrievability(elapsed_days, s);
            if rating == 1 {
                let sf = w[11] * d.powf(-w[12]) * ((s + 1.0).powf(w[13]) - 1.0) * (w[14] * (1.0 - r)).exp();
                sf.min(s / (w[17] * w[18]).exp())
            } else {
                let hard = if rating == 2 { w[15] } else { 1.0 };
                let easy = if rating == 4 { w[16] } else { 1.0 };
                s * (w[8].exp() * (11.0 - d) * s.powf(-w[9]) * ((w[10] * (1.0 - r)).exp() - 1.0) * hard * easy + 1.0)
            }
        };
        MemoryState { stability: new_s.clamp(0.001, 36500.0), difficulty: new_d }
    }

    /// Rough memory state for a card that only has SM-2 history.
    pub fn from_sm2(ivl_days: i64, factor_permille: i64) -> MemoryState {
        let ease = if factor_permille > 0 { factor_permille as f32 / 1000.0 } else { 2.5 };
        MemoryState {
            stability: (ivl_days.max(1)) as f32,
            difficulty: (5.0 + (2.5 - ease) * 4.17).clamp(1.0, 10.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interval_at_90_percent_equals_stability() {
        let f = Fsrs::default();
        let i = f.interval(10.0, 0.9);
        assert!((i - 10.0).abs() < 0.01, "{i}");
        let f5 = Fsrs::new(&DEFAULT_PARAMS[..19]);
        assert!((f5.interval(10.0, 0.9) - 10.0).abs() < 0.01);
    }

    #[test]
    fn good_grows_again_shrinks() {
        let f = Fsrs::default();
        let s0 = f.initial_state(3);
        let good = f.next_state(Some(s0), s0.stability, 3);
        let again = f.next_state(Some(s0), s0.stability, 1);
        assert!(good.stability > s0.stability);
        assert!(again.stability < s0.stability);
        assert!(again.difficulty > s0.difficulty);
    }
}

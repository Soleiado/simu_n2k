//! État de simulation : variations temporelles des valeurs.

use std::collections::HashMap;
use std::time::Instant;

use crate::model::{Variation, VariationMode};

/// État vivant de la simulation (temps écoulé + générateur + marches aléatoires).
pub struct SimState {
    start: Instant,
    rng: XorShift64,
    walk: HashMap<(u64, usize), (u64, f64)>,
}

impl SimState {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
            rng: XorShift64::new(0x9E37_79B9_7F4A_7C15),
            walk: HashMap::new(),
        }
    }

    pub fn reset(&mut self) {
        self.start = Instant::now();
        self.walk.clear();
    }

    fn elapsed_secs(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }

    /// Applique la variation à une valeur de base (unité native du champ).
    ///
    /// `key` identifie la (PGN, champ) concernée ; il doit être unique par
    /// instance de PGN configurée (on utilise l'identifiant interne).
    pub fn vary(&mut self, base: f64, var: &Variation, key: (u64, usize)) -> f64 {
        match var.mode {
            VariationMode::None => base,
            VariationMode::Sine => {
                let t = self.elapsed_secs();
                let phase = (key.0 as f64 * 0.618_033_9) + key.1 as f64 * 0.31;
                base + var.amplitude
                    * (std::f64::consts::TAU * t / var.period_s.max(0.1) + phase).sin()
            }
            VariationMode::Sawtooth => {
                let t = self.elapsed_secs();
                base + var.amplitude * (t / var.period_s.max(0.1)).fract()
            }
            VariationMode::Noise => {
                let t = self.elapsed_secs();
                let idx = (t / var.period_s.max(0.1)) as u64;
                let r = hash01(key, idx);
                base + var.amplitude * (2.0 * r - 1.0)
            }
            VariationMode::Walk => {
                let t = self.elapsed_secs();
                let interval = var.period_s.max(0.1);
                let idx = (t / interval) as u64;
                let amp = var.amplitude.abs();
                let step = amp * 0.2;
                let e = self.walk.entry(key).or_insert((idx, 0.0));
                if idx > e.0 {
                    for _ in e.0..idx {
                        let d = (self.rng.next_f64() * 2.0 - 1.0) * step;
                        e.1 = (e.1 + d).clamp(-amp, amp);
                    }
                    e.0 = idx;
                }
                base + e.1
            }
        }
    }
}

/// Hash déterministe → [0,1) pour le bruit (stable dans le temps, variable par pas).
fn hash01(key: (u64, usize), idx: u64) -> f64 {
    let mut x = key.0 ^ (key.1 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= idx.wrapping_mul(0x94D0_49BB_1331_11EB);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    (x >> 11) as f64 / (1u64 << 53) as f64
}

/// Générateur pseudo-aléatoire déterministe (xorshift64*).
struct XorShift64 {
    state: u64,
}

impl XorShift64 {
    fn new(seed: u64) -> Self {
        Self { state: seed.max(1) }
    }
    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn var(mode: VariationMode, amp: f64, period: f64) -> Variation {
        Variation { mode, amplitude: amp, period_s: period }
    }

    #[test]
    fn none_returns_base() {
        let mut sim = SimState::new();
        let v = var(VariationMode::None, 10.0, 1.0);
        assert_eq!(sim.vary(42.0, &v, (1, 0)), 42.0);
    }

    #[test]
    fn variations_stay_bounded() {
        let mut sim = SimState::new();
        let amp = 5.0;
        for (i, mode) in [
            VariationMode::Sine,
            VariationMode::Noise,
            VariationMode::Sawtooth,
            VariationMode::Walk,
        ]
        .into_iter()
        .enumerate()
        {
            let v = var(mode, amp, 2.0);
            for k in 0..20 {
                let x = sim.vary(100.0, &v, (10 + i as u64, k));
                assert!(
                    (100.0 - amp) <= x && x <= (100.0 + amp),
                    "mode {mode:?} sort des bornes : {x}"
                );
            }
        }
    }
}

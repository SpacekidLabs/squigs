//! Self-contained instruments and processors: one state per box, prepared with the
//! graph, reset in place.
use crate::{
    drums::{Hat, Kick, Snare},
    parser::{Kind, Module},
};

pub enum Unit {
    Kick(Kick),
    Snare(Snare),
    Hat(Hat),
}
impl Unit {
    pub fn new(kind: Kind, _rate: f32, seed: u32) -> Option<Self> {
        Some(match kind {
            Kind::Kick => Self::Kick(Kick::default()),
            Kind::Snare => Self::Snare(Snare::new(seed)),
            Kind::Hat => Self::Hat(Hat::new(seed)),
            _ => return None,
        })
    }
    pub fn reset(&mut self, seed: u32) {
        match self {
            Self::Kick(unit) => *unit = Kick::default(),
            Self::Snare(unit) => *unit = Snare::new(seed),
            Self::Hat(unit) => *unit = Hat::new(seed),
        }
    }
    pub fn process(&mut self, input: f32, m: &Module, rate: f32) -> f32 {
        match self {
            Self::Kick(unit) => unit.process(input, m, rate),
            Self::Snare(unit) => unit.process(input, m, rate),
            Self::Hat(unit) => unit.process(input, m, rate),
        }
    }
}

/// A rising edge through 0.5.
#[derive(Default)]
pub struct Edge(bool);
impl Edge {
    pub fn rises(&mut self, value: f32) -> bool {
        let high = value >= 0.5;
        let rises = high && !self.0;
        self.0 = high;
        rises
    }
}

/// Joins a restarted sound to what was still sounding, over about 2 ms.
#[derive(Default)]
pub struct Join {
    last: f32,
    offset: f32,
}
impl Join {
    /// `restarted` with `x` the first sample of the new sound.
    pub fn process(&mut self, x: f32, restarted: bool, rate: f32) -> f32 {
        self.offset = if restarted {
            self.last - x
        } else {
            self.offset * (-1.0 / (0.002 * rate)).exp()
        };
        let x = x + self.offset;
        self.last = if x.is_finite() { x } else { 0.0 };
        self.last
    }
}

/// Falls by 60 dB over `seconds`.
pub fn fall(seconds: f32, rate: f32) -> f32 {
    (-6.908 / (seconds.max(0.001) * rate)).exp()
}

pub struct Noise(u32);
impl Noise {
    pub fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(747_796_405).wrapping_add(1).max(1))
    }
    /// −1…1
    pub fn sample(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

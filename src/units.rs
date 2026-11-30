//! Self-contained instruments and processors: one state per box, prepared with the
//! graph, reset in place.
use crate::{
    chaos::{ColorNoise, Crackle, Dust, Gendy, Logistic, Lorenz},
    drums::{Hat, Kick, Snare},
    parser::{Kind, Module},
    physical::{Blown, Bowed, Plucked, Struck},
    poly::Player,
    synth::Synth,
};

pub enum Unit {
    Kick(Kick),
    Snare(Snare),
    Hat(Hat),
    Synth(Synth),
    Voices(Box<Player>),
    Struck(Struck),
    Plucked(Plucked),
    Bowed(Bowed),
    Blown(Blown),
    ColorNoise(ColorNoise),
    Dust(Dust),
    Crackle(Crackle),
    Logistic(Logistic),
    Lorenz(Lorenz),
    Gendy(Gendy),
}
impl Unit {
    pub fn new(kind: Kind, rate: f32, seed: u32) -> Option<Self> {
        Some(match kind {
            Kind::Kick => Self::Kick(Kick::default()),
            Kind::Snare => Self::Snare(Snare::new(seed)),
            Kind::Hat => Self::Hat(Hat::new(seed)),
            Kind::Synth => Self::Synth(Synth::default()),
            Kind::ColorNoise => Self::ColorNoise(ColorNoise::new(seed)),
            Kind::Dust => Self::Dust(Dust::new(seed)),
            Kind::Crackle => Self::Crackle(Crackle::default()),
            Kind::Logistic => Self::Logistic(Logistic::default()),
            Kind::Lorenz => Self::Lorenz(Lorenz::default()),
            Kind::Gendy => Self::Gendy(Gendy::new(seed)),
            Kind::Struck => Self::Struck(Struck::default()),
            Kind::Plucked => Self::Plucked(Plucked::new(rate, seed)),
            Kind::Bowed => Self::Bowed(Bowed::new(rate)),
            Kind::Blown => Self::Blown(Blown::new(rate, seed)),
            Kind::Voices => Self::Voices(Box::default()),
            _ => return None,
        })
    }
    pub fn reset(&mut self, seed: u32) {
        match self {
            Self::Kick(unit) => *unit = Kick::default(),
            Self::Snare(unit) => *unit = Snare::new(seed),
            Self::Hat(unit) => *unit = Hat::new(seed),
            Self::Synth(unit) => *unit = Synth::default(),
            Self::Voices(unit) => **unit = Player::default(),
            Self::Struck(unit) => *unit = Struck::default(),
            Self::Plucked(unit) => unit.reset(seed),
            Self::Bowed(unit) => unit.reset(),
            Self::Blown(unit) => unit.reset(seed),
            Self::ColorNoise(unit) => *unit = ColorNoise::new(seed),
            Self::Dust(unit) => *unit = Dust::new(seed),
            Self::Crackle(unit) => *unit = Crackle::default(),
            Self::Logistic(unit) => *unit = Logistic::default(),
            Self::Lorenz(unit) => *unit = Lorenz::default(),
            Self::Gendy(unit) => *unit = Gendy::new(seed),
        }
    }
    pub fn process(&mut self, input: f32, m: &Module, rate: f32, ports: &mut [f32]) -> f32 {
        match self {
            Self::Kick(unit) => unit.process(input, m, rate),
            Self::Snare(unit) => unit.process(input, m, rate),
            Self::Hat(unit) => unit.process(input, m, rate),
            Self::Synth(unit) => unit.process(m, rate),
            // Played by the engine, which knows the copies.
            Self::Voices(_) => 0.0,
            Self::Struck(unit) => unit.process(input, m, rate),
            Self::Plucked(unit) => unit.process(input, m, rate),
            Self::Bowed(unit) => unit.process(input, m, rate),
            Self::Blown(unit) => unit.process(input, m, rate),
            Self::ColorNoise(unit) => unit.process(m, rate),
            Self::Dust(unit) => unit.process(m, rate, ports),
            Self::Crackle(unit) => unit.process(m, rate),
            Self::Logistic(unit) => unit.process(m, rate),
            Self::Lorenz(unit) => unit.process(m, rate, ports),
            Self::Gendy(unit) => unit.process(m, rate),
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

/// Sine, saw and pulse at a phase, the last two without the aliasing of hard edges.
pub fn oscillator(phase: f32, step: f32, width: f32) -> [f32; 3] {
    let edge = |t: f32| {
        if step <= 0.0 {
            0.0
        } else if t < step {
            let t = t / step;
            t + t - t * t - 1.0
        } else if t > 1.0 - step {
            let t = (t - 1.0) / step;
            t * t + t + t + 1.0
        } else {
            0.0
        }
    };
    let pulse = if phase < width { 1.0 } else { -1.0 };
    // The mean of an uneven pulse is taken away.
    [
        (phase * std::f32::consts::TAU).sin(),
        2.0 * phase - 1.0 - edge(phase),
        pulse + edge(phase) - edge((phase + 1.0 - width).fract()) - (2.0 * width - 1.0),
    ]
}

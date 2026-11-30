//! KICK, SNARE and HAT: drum voices that need only a trigger. The trigger can come in
//! through the body or the Trigger parameter; Velocity is read when it arrives.
use crate::{
    parser::Module,
    units::{fall, Edge, Join, Noise},
};
use std::f32::consts::{PI, TAU};

/// What all three share: the trigger, its level and the joining of retriggers.
#[derive(Default)]
struct Strike {
    edge: Edge,
    level: f32,
    join: Join,
    /// Samples since the trigger, up to a few milliseconds.
    age: f32,
}
impl Strike {
    fn trigger(&mut self, input: f32, m: &Module) -> bool {
        self.age += 1.0;
        let rises = self.edge.rises(input.max(m.trigger));
        if rises {
            self.level = m.velocity.clamp(0.0, 1.0);
            self.age = 0.0;
        }
        rises
    }
    /// A short fade-in for parts that would start at full level.
    fn attack(&self, rate: f32) -> f32 {
        (self.age / (0.0005 * rate)).min(1.0)
    }
}

#[derive(Default)]
pub struct Kick {
    strike: Strike,
    phase: f32,
    body: f32,
    sweep: f32,
    tick: f32,
}
impl Kick {
    pub fn process(&mut self, input: f32, m: &Module, rate: f32) -> f32 {
        let struck = self.strike.trigger(input, m);
        if struck {
            self.phase = 0.0;
            self.body = 1.0;
            self.sweep = 1.0;
            self.tick = 1.0;
        }
        let x = (self.phase * TAU).sin() * self.body;
        let depth = m.depth.clamp(0.0, 1.0);
        let hz = m.frequency * (1.0 + depth * (5.0 * self.sweep + 14.0 * self.tick));
        self.phase = (self.phase + hz.clamp(0.0, rate * 0.45) / rate).fract();
        self.body *= fall(m.decay, rate);
        self.sweep *= fall(0.16, rate);
        self.tick *= fall(0.025, rate);
        let drive = m.drive.clamp(0.0, 100.0);
        let x = if drive > 0.05 {
            (x * drive).tanh() / drive.tanh()
        } else {
            x
        };
        self.strike
            .join
            .process(x * self.strike.level, struck, rate)
            * m.amplitude
    }
}

pub struct Snare {
    strike: Strike,
    noise: Noise,
    phases: [f32; 2],
    tone: f32,
    wires: f32,
    low: [f32; 2],
}
impl Snare {
    pub fn new(seed: u32) -> Self {
        Self {
            strike: Strike::default(),
            noise: Noise::new(seed),
            phases: [0.0; 2],
            tone: 0.0,
            wires: 0.0,
            low: [0.0; 2],
        }
    }
    pub fn process(&mut self, input: f32, m: &Module, rate: f32) -> f32 {
        let struck = self.strike.trigger(input, m);
        if struck {
            self.phases = [0.0; 2];
            self.tone = 1.0;
            self.wires = 1.0;
        }
        let mut tone = 0.0;
        for (phase, ratio) in self.phases.iter_mut().zip([1.0, 1.59]) {
            tone += (*phase * TAU).sin() * 0.5;
            let hz = m.frequency * ratio * (1.0 + 0.6 * self.tone * self.tone);
            *phase = (*phase + hz.clamp(0.0, rate * 0.45) / rate).fract();
        }
        // Between two one-pole low-passes lies the band of the wires.
        let top = 2500.0 + 9500.0 * m.brightness.clamp(0.0, 1.0);
        for (low, hz) in self.low.iter_mut().zip([600.0, top]) {
            let x = self.noise.sample();
            *low += (1.0 - (-TAU * hz.min(rate * 0.45) / rate).exp()) * (x - *low);
        }
        let wires = (self.low[1] - self.low[0]) * self.wires * self.strike.attack(rate);
        let mix = m.mix.clamp(0.0, 1.0);
        let x = tone * self.tone * (1.0 - mix) + wires * 1.6 * mix;
        self.tone *= fall(m.decay * 0.6, rate);
        self.wires *= fall(m.decay, rate);
        self.strike
            .join
            .process(x * self.strike.level, struck, rate)
            * m.amplitude
    }
}

pub struct Hat {
    strike: Strike,
    noise: Noise,
    phases: [f32; 6],
    body: f32,
    filter: [f32; 2],
}
impl Hat {
    pub fn new(seed: u32) -> Self {
        Self {
            strike: Strike::default(),
            noise: Noise::new(seed),
            phases: [0.0; 6],
            body: 0.0,
            filter: [0.0; 2],
        }
    }
    pub fn process(&mut self, input: f32, m: &Module, rate: f32) -> f32 {
        let struck = self.strike.trigger(input, m);
        if struck {
            self.body = 1.0;
        }
        // Six unrelated pulses, then everything below a few kilohertz taken away.
        let mut metal = 0.0;
        for (phase, ratio) in self
            .phases
            .iter_mut()
            .zip([1.0, 1.483, 1.8, 2.546, 2.63, 3.897])
        {
            let step = (m.frequency.abs() * ratio).min(rate * 0.45) / rate;
            metal += pulse(*phase, step);
            *phase = (*phase + step).fract();
        }
        let source = metal * 0.16 + self.noise.sample() * 0.3;
        let cutoff = 3500.0 + 6000.0 * m.brightness.clamp(0.0, 1.0);
        let g = (PI * cutoff.min(rate * 0.45) / rate).tan();
        let a = 1.0 / (1.0 + g * (g + 1.2));
        let band = a * (self.filter[0] + g * (source - self.filter[1]));
        let low = self.filter[1] + g * band;
        self.filter = [2.0 * band - self.filter[0], 2.0 * low - self.filter[1]];
        let high = source - 1.2 * band - low;
        let x = high * self.body * self.strike.attack(rate);
        self.body *= fall(m.decay, rate);
        self.strike
            .join
            .process(x * self.strike.level, struck, rate)
            * m.amplitude
    }
}

/// A square wave with its edges rounded over one sample.
fn pulse(phase: f32, step: f32) -> f32 {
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
    (if phase < 0.5 { 1.0 } else { -1.0 }) + edge(phase) - edge((phase + 0.5).fract())
}

#[cfg(test)]
mod tests {
    use crate::{parser, units::Unit};

    /// Plays a label with triggers at the given samples.
    fn play(label: &str, triggers: &[usize], samples: usize, rate: f32) -> Vec<f32> {
        let m = parser::parse(label).unwrap();
        let mut unit = Unit::new(m.kind, rate, 3).unwrap();
        (0..samples)
            .map(|i| {
                let high = triggers.iter().any(|t| (*t..t + 40).contains(&i));
                unit.process(high as u8 as f32, &m, rate)
            })
            .collect()
    }
    fn power(x: &[f32]) -> f32 {
        x.iter().map(|x| x * x).sum::<f32>() / x.len() as f32
    }
    fn largest_step(x: &[f32]) -> f32 {
        x.windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max)
    }

    #[test]
    fn each_drum_needs_only_a_trigger_and_dies_away() {
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            for label in ["KICK", "SNARE", "HAT"] {
                assert_eq!(
                    power(&play(label, &[], 4000, rate)),
                    0.0,
                    "{label} untriggered"
                );
                let out = play(label, &[100], (rate * 3.0) as usize, rate);
                assert_eq!(power(&out[..100]), 0.0);
                let peak = out.iter().fold(0.0f32, |m, x| m.max(x.abs()));
                assert!((0.15..1.1).contains(&peak), "{label}: peak {peak}");
                let end = &out[(rate * 2.5) as usize..];
                assert!(power(end) < 1e-8, "{label} rings on");
            }
        }
    }

    #[test]
    fn retriggers_do_not_click() {
        for label in ["KICK\nDECAY 1 s", "SNARE\nDECAY 0.5 s", "HAT\nDECAY 0.5 s"] {
            let once = play(label, &[100], 12_000, 48_000.0);
            let again = play(label, &[100, 2000, 2333, 5001, 7777], 12_000, 48_000.0);
            // At a retrigger nothing moves faster than in a single hit.
            let (single, repeated) = (largest_step(&once), largest_step(&again));
            assert!(
                repeated <= single * 1.35,
                "{label}: {repeated} for {single}"
            );
        }
    }

    #[test]
    fn velocity_sets_the_level_and_the_kick_is_in_tune() {
        for label in ["KICK", "SNARE", "HAT"] {
            let loud = power(&play(label, &[0], 8000, 48_000.0));
            let soft = power(&play(
                &format!("{label}\nVELOCITY 0.5"),
                &[0],
                8000,
                48_000.0,
            ));
            assert!((soft / loud - 0.25).abs() < 0.02, "{label}");
        }
        // Once the sweep is over, 60 Hz is 60 Hz.
        let out = play("KICK\nFREQ 60\nDECAY 3 s\nDRIVE 0", &[0], 48_000, 48_000.0);
        let crossings = out[24_000..]
            .windows(2)
            .filter(|w| w[0] <= 0.0 && w[1] > 0.0)
            .count();
        assert!((29..=31).contains(&crossings), "{crossings}");
    }
}

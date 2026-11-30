//! STRUCK, PLUCKED, BOWED and BLOWN: modelled bodies. RESONATOR BANK rings with whatever
//! comes in; these bring their own way of being set in motion.
//!
//! They stay stable however fast pitch and excitation move: lines are read between two
//! neighbours and returned at less than full level, and what meets them is bounded.
use crate::{
    parser::Module,
    units::{fall, Edge, Noise},
};
use std::f32::consts::{PI, TAU};

const LOWEST: f32 = 20.0;

fn bounded(x: f32, limit: f32) -> f32 {
    if x.is_finite() {
        x.clamp(-limit, limit)
    } else {
        0.0
    }
}

struct Line {
    data: Vec<f32>,
    cursor: usize,
}
impl Line {
    fn new(rate: f32) -> Self {
        Self {
            data: vec![0.0; (rate / LOWEST) as usize + 8],
            cursor: 0,
        }
    }
    fn reset(&mut self) {
        self.data.fill(0.0);
        self.cursor = 0;
    }
    /// What was written `delay` samples ago, 1 the last.
    fn read(&self, delay: f32) -> f32 {
        let delay = delay.clamp(1.0, (self.data.len() - 2) as f32);
        let whole = delay as usize;
        let at = |back: usize| self.data[(self.cursor + self.data.len() - back) % self.data.len()];
        let (a, b) = (at(whole), at(whole + 1));
        a + (b - a) * (delay - whole as f32)
    }
    fn write(&mut self, x: f32) {
        self.data[self.cursor] = bounded(x, 16.0);
        self.cursor = (self.cursor + 1) % self.data.len();
    }
}

/// A one-pole low-pass and by how many samples it is late at a frequency.
#[derive(Default)]
struct Damper(f32);
impl Damper {
    fn pole(m: &Module, hz: f32, rate: f32) -> f32 {
        let corner = 900.0 * (m.brightness.clamp(0.0, 1.0) * 4.2).exp2();
        // Never so low that the note itself is lost.
        (-TAU * corner.max(3.0 * hz).min(rate * 0.45) / rate).exp()
    }
    fn process(&mut self, x: f32, pole: f32) -> f32 {
        self.0 = x + (self.0 - x) * pole;
        self.0
    }
    fn late(pole: f32, hz: f32, rate: f32) -> f32 {
        let w = TAU * hz / rate;
        (pole * w.sin()).atan2(1.0 - pole * w.cos()) / w
    }
}

/// Keeps the steady part of breath and bow out of the sound.
#[derive(Default)]
struct Steady(f32);
impl Steady {
    fn process(&mut self, x: f32, rate: f32) -> f32 {
        self.0 += (1.0 - (-TAU * 12.0 / rate).exp()) * (x - self.0);
        x - self.0
    }
}

/// The player's arm or lungs: up over Attack, down over Release.
#[derive(Default)]
struct Effort(f32);
impl Effort {
    fn process(&mut self, m: &Module, rate: f32) -> f32 {
        let step = if m.gate >= 0.5 {
            1.0 / (m.attack * rate)
        } else {
            -1.0 / (m.release * rate)
        };
        self.0 = (self.0 + step).clamp(0.0, 1.0);
        let velocity = m.velocity.clamp(0.0, 1.0);
        self.0 * self.0 * (3.0 - 2.0 * self.0) * velocity
    }
}

fn pitch(m: &Module, rate: f32) -> f32 {
    bounded(m.frequency, rate).abs().clamp(LOWEST, rate * 0.2)
}

const MODES: usize = 6;
/// A bar, free at both ends.
const RATIOS: [f32; MODES] = [1.0, 2.756, 5.404, 8.933, 13.345, 18.638];
#[derive(Default)]
pub struct Struck {
    edge: Edge,
    modes: [[f32; 2]; MODES],
    gains: [f32; MODES],
    hammer: f32,
    length: f32,
    level: f32,
}
impl Struck {
    pub fn process(&mut self, input: f32, m: &Module, rate: f32) -> f32 {
        let hz = pitch(m, rate);
        let hardness = m.brightness.clamp(0.0, 1.0);
        if self.edge.rises(m.trigger) {
            self.length = rate * 0.006 * (-hardness * 5.0).exp2();
            self.hammer = 0.0;
            self.level = m.velocity.clamp(0.0, 1.0);
            let place = 0.05 + 0.45 * m.position.clamp(0.0, 1.0);
            for (i, gain) in self.gains.iter_mut().enumerate() {
                *gain = ((i + 1) as f32 * PI * place).sin().abs() / (1.0 + 0.35 * i as f32);
            }
        }
        let mut push = 0.0;
        if self.hammer < self.length {
            let shape = 1.0 - (TAU * (self.hammer + 0.5) / self.length).cos();
            push = shape / self.length * self.level;
            self.hammer += 1.0;
        }
        let input = bounded(input, 4.0) * 0.05;
        let mut sum = 0.0;
        for (i, mode) in self.modes.iter_mut().enumerate() {
            let hz = hz * RATIOS[i];
            let w = TAU * hz.min(rate * 0.5) / rate;
            let high = i as f32 * (3.0 - 2.5 * m.material.clamp(0.0, 1.0));
            let keep = fall(m.decay / (1.0 + high * 0.6), rate);
            let room = ((0.49 - hz / rate) * 50.0).clamp(0.0, 1.0);
            let (sin, cos) = w.sin_cos();
            let x = mode[0] + push * self.gains[i] + input / (1.0 + i as f32);
            *mode = [
                bounded((x * cos - mode[1] * sin) * keep, 16.0),
                bounded((x * sin + mode[1] * cos) * keep, 16.0),
            ];
            sum += mode[1] * room;
        }
        sum * 0.5 * m.amplitude
    }
}

pub struct Plucked {
    edge: Edge,
    noise: Noise,
    line: Line,
    damper: Damper,
    soft: [f32; 2],
    burst: f32,
    period: f32,
    level: f32,
    steady: Steady,
}
impl Plucked {
    pub fn new(rate: f32, seed: u32) -> Self {
        Self {
            edge: Edge::default(),
            noise: Noise::new(seed),
            line: Line::new(rate),
            damper: Damper::default(),
            soft: [0.0; 2],
            burst: 0.0,
            period: 1.0,
            level: 0.0,
            steady: Steady::default(),
        }
    }
    pub fn reset(&mut self, seed: u32) {
        self.line.reset();
        let data = std::mem::take(&mut self.line.data);
        *self = Self {
            edge: Edge::default(),
            noise: Noise::new(seed),
            line: Line { data, cursor: 0 },
            damper: Damper::default(),
            soft: [0.0; 2],
            burst: 0.0,
            period: 1.0,
            level: 0.0,
            steady: Steady::default(),
        };
    }
    pub fn process(&mut self, input: f32, m: &Module, rate: f32) -> f32 {
        let hz = pitch(m, rate);
        let pole = Damper::pole(m, hz, rate);
        if self.edge.rises(m.trigger) {
            self.period = rate / hz;
            self.burst = self.period;
            self.level = m.velocity.clamp(0.0, 1.0);
        }
        let mut x = bounded(input, 4.0) * 0.5;
        if self.burst > 0.0 {
            // A period of noise, the softer the darker; the place of the finger takes
            // some partials away.
            let passed = 1.0 - self.burst / self.period;
            let place = 0.5 * m.position.clamp(0.0, 1.0);
            let sign = if passed < place { -1.0 } else { 1.0 };
            let edge = (passed * 12.0).min((1.0 - passed) * 12.0).clamp(0.0, 1.0);
            x += sign * self.noise.sample() * edge * self.level;
            self.burst -= 1.0;
        }
        // The harder, the more partials; about the same loudness either way.
        let force = m.brightness.clamp(0.0, 1.0) * (0.3 + 0.7 * self.level);
        let corner = (hz * (1.5 + force * 4.0).exp2()).min(rate * 0.3);
        let soft = 1.0 - (-TAU * corner / rate).exp();
        x *= ((2.0 - soft) / soft).sqrt().min(6.0);
        self.soft[0] += soft * (x - self.soft[0]);
        self.soft[1] += soft * (self.soft[0] - self.soft[1]);
        let delay = rate / hz - Damper::late(pole, hz, rate);
        let back = self.damper.process(self.line.read(delay), pole);
        let keep = fall(m.decay, hz).min(0.9999);
        let x = self.soft[1] + back * keep;
        self.line.write(x);
        self.steady.process(x, rate) * 0.7 * m.amplitude
    }
}

pub struct Bowed {
    effort: Effort,
    bridge: Line,
    neck: Line,
    damper: Damper,
    place: f32,
    steady: Steady,
}
impl Bowed {
    pub fn new(rate: f32) -> Self {
        Self {
            effort: Effort::default(),
            bridge: Line::new(rate),
            neck: Line::new(rate),
            damper: Damper::default(),
            place: 0.13,
            steady: Steady::default(),
        }
    }
    pub fn reset(&mut self) {
        self.effort = Effort::default();
        self.bridge.reset();
        self.neck.reset();
        self.damper = Damper::default();
        self.place = 0.13;
        self.steady = Steady::default();
    }
    pub fn process(&mut self, input: f32, m: &Module, rate: f32) -> f32 {
        let hz = pitch(m, rate);
        let pole = Damper::pole(m, hz, rate);
        let effort = self.effort.process(m, rate);
        let wanted = 0.04 + 0.4 * m.position.clamp(0.0, 1.0);
        self.place += (wanted - self.place) * (1.0 - (-1.0 / (0.005 * rate)).exp());
        let length = rate / hz - Damper::late(pole, hz, rate);
        let bridge = -self
            .damper
            .process(self.bridge.read(length * self.place), pole)
            * 0.95;
        let neck = -self.neck.read(length * (1.0 - self.place));
        let speed = 0.03 + 0.2 * effort + 0.2 * bounded(input, 4.0);
        let slip = speed * effort.min(0.1) * 10.0 - bridge - neck;
        // The hair holds the string at low relative speeds and lets go at high ones.
        let slope = 5.0 - 4.0 * m.depth.clamp(0.0, 1.0);
        let grip = ((slip * slope).abs() + 0.75).powi(-4).clamp(0.01, 0.98);
        let push = bounded(slip * grip, 4.0) * (effort * 10.0).min(1.0);
        self.neck.write(bridge + push);
        self.bridge.write(neck + push);
        self.steady.process(bridge, rate) * 1.4 * m.amplitude
    }
}

pub struct Blown {
    effort: Effort,
    noise: Noise,
    line: Line,
    last: f32,
    steady: Steady,
}
impl Blown {
    pub fn new(rate: f32, seed: u32) -> Self {
        Self {
            effort: Effort::default(),
            noise: Noise::new(seed),
            line: Line::new(rate),
            last: 0.0,
            steady: Steady::default(),
        }
    }
    pub fn reset(&mut self, seed: u32) {
        self.effort = Effort::default();
        self.noise = Noise::new(seed);
        self.line.reset();
        self.last = 0.0;
        self.steady = Steady::default();
    }
    pub fn process(&mut self, input: f32, m: &Module, rate: f32) -> f32 {
        let hz = pitch(m, rate);
        let effort = self.effort.process(m, rate);
        let air = self.noise.sample() * m.breathiness.clamp(0.0, 1.0) * 0.5;
        let breath = bounded(
            effort * (0.55 + 0.35 * effort) * (1.0 + air) + 0.5 * bounded(input, 4.0),
            2.0,
        );
        // The bell returns the lows, upside down.
        let delay = rate / hz * 0.5 - 0.5;
        let out = self.line.read(delay);
        let returned = -0.475 * (out + self.last);
        self.last = out;
        let difference = returned - breath;
        // The reed closes as the pressure across it grows.
        let reed = (0.7 - (0.1 + 0.4 * m.brightness.clamp(0.0, 1.0)) * difference).clamp(-1.0, 1.0);
        self.line.write(breath + difference * reed);
        self.steady.process(out, rate) * 0.6 * m.amplitude
    }
}

#[cfg(test)]
mod tests {
    use crate::{audio::Engine, graph::Graph, model::*, parser, parser::*, units::Unit};

    const KINDS: [&str; 4] = ["STRUCK", "PLUCKED", "BOWED", "BLOWN"];

    fn play(text: &str, rate: f32, seconds: f32, on: impl Fn(f32) -> bool) -> Vec<f32> {
        let mut m = parser::parse(text).unwrap();
        let mut unit = Unit::new(m.kind, rate, 7).unwrap();
        (0..(rate * seconds) as usize)
            .map(|i| {
                let on = on(i as f32 / rate) as u8 as f32;
                m.gate = on;
                m.trigger = on;
                unit.process(0.0, &m, rate, &mut [0.0; OUTPUTS])
            })
            .collect()
    }
    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|x| x * x).sum::<f32>() / x.len() as f32).sqrt()
    }
    /// The period by which the sound is most like itself, as a frequency.
    fn tune(x: &[f32], hz: f32, rate: f32) -> f32 {
        let likeness = |lag: usize| {
            let n = x.len() - lag;
            let (mut sum, mut a, mut b) = (0.0f64, 0.0f64, 0.0f64);
            for i in 0..n {
                let (p, q) = (x[i] as f64, x[i + lag] as f64);
                sum += p * q;
                a += p * p;
                b += q * q;
            }
            sum / (a * b).sqrt().max(1e-30)
        };
        // Over several periods for precision.
        let periods = (hz * 0.04).ceil().max(2.0);
        let centre = rate / hz * periods;
        let reach = (rate / hz * 0.3).max(2.0);
        let best = ((centre - reach) as usize..=(centre + reach) as usize)
            .max_by(|a, b| likeness(*a).total_cmp(&likeness(*b)))
            .unwrap();
        let (a, b, c) = (likeness(best - 1), likeness(best), likeness(best + 1));
        let shift = 0.5 * (a - c) / (a - 2.0 * b + c);
        rate * periods / (best as f32 + shift as f32)
    }

    #[test]
    fn each_sounds_when_excited_and_falls_silent() {
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            for kind in KINDS {
                assert!(
                    rms(&play(kind, rate, 0.5, |_| false)) < 1.0e-4,
                    "{kind} untouched"
                );
                let text = format!("{kind}\nDECAY 0.5 s");
                let x = play(&text, rate, 4.0, |t| (0.1..1.0).contains(&t));
                let middle = rms(&x[(rate * 0.15) as usize..(rate * 0.4) as usize]);
                let peak = x.iter().fold(0.0f32, |m, x| m.max(x.abs()));
                assert!(middle > 0.02, "{kind} at {rate}: {middle}");
                println!("{kind} {rate}: rms {middle} peak {peak}");
                assert!((0.1..1.3).contains(&peak), "{kind} at {rate}: peak {peak}");
                let end = rms(&x[(rate * 3.5) as usize..]);
                assert!(end < 1.0e-3, "{kind} at {rate} rings on at {end}");
            }
        }
    }

    #[test]
    fn they_are_in_tune() {
        for rate in [44_100.0, 96_000.0] {
            for kind in KINDS {
                for hz in [82.0, 220.0, 587.0, 1109.0] {
                    let text = format!("{kind}\n{hz} Hz\nDECAY 4 s\nBREATHINESS 0");
                    let x = play(&text, rate, 1.0, |t| t > 0.01);
                    let x = &x[(rate * 0.4) as usize..(rate * 0.7) as usize];
                    let cents = 1200.0 * (tune(x, hz, rate) / hz).log2();
                    assert!(
                        cents.abs() < 20.0,
                        "{kind} {hz} Hz at {rate}: {cents} cents"
                    );
                }
            }
        }
    }

    #[test]
    fn audio_rate_pitch_and_excitation_stay_stable() {
        for kind in KINDS {
            for extra in [
                "",
                "DECAY 10 s\nBRIGHTNESS 1\nDEPTH 1",
                "POSITION 0\nBRIGHTNESS 0\nDEPTH 0",
            ] {
                let text = format!("{kind}\n400 Hz\n{extra}");
                let strike = match kind {
                    "STRUCK" | "PLUCKED" => Param::Trigger,
                    _ => Param::Gate,
                };
                let wire = |a, param, amount| (a, Output::Main, 2, param, amount, Mapping::Linear);
                let p = crate::recipes::assemble(
                    &[
                        ("NOISE\nAMP 1", 0.0, 0.0),
                        ("SQUARE\n5003 Hz\nAMP 1", 0.0, 0.0),
                        (&text, 0.0, 0.0),
                    ],
                    &[
                        wire(0, Some(Param::Frequency), 8000.0),
                        wire(1, Some(Param::Frequency), 8000.0),
                        wire(0, Some(strike), 1.0),
                        wire(1, Some(Param::Velocity), 1.0),
                        wire(0, (kind != "BLOWN").then_some(Param::Position), 1.0),
                        wire(0, None, 8.0),
                    ],
                );
                let graph = Graph::from_project(&p);
                assert!(graph.warnings.is_empty(), "{:?}", graph.warnings);
                let mut e = Engine::new(&graph, 48_000.0);
                for i in 0..240_000 {
                    e.sample_stereo(true, false);
                    let x = e.value(3).unwrap();
                    assert!(x.is_finite() && x.abs() < 50.0, "{text}: {x} at {i}");
                }
            }
        }
    }

    #[test]
    fn cables_dropped_on_the_body_find_pitch_and_excitation() {
        for (kind, excite) in [
            ("STRUCK", Param::Trigger),
            ("PLUCKED", Param::Trigger),
            ("BOWED", Param::Gate),
            ("BLOWN", Param::Gate),
        ] {
            for (source, output, landing) in [
                ("KEYBOARD", Output::Main, Some(Param::Frequency)),
                ("KEYBOARD", Output::Gate, Some(excite)),
                ("CLOCK", Output::Main, Some(excite)),
                ("NOISE", Output::Main, None),
            ] {
                let mut p = crate::recipes::assemble(
                    &[(source, 0.0, 0.0), (kind, 1.0, 0.0)],
                    &[(0, output, 1, None, 1.0, Mapping::Linear)],
                );
                crate::graph::interpret_new_connection(&mut p, 3);
                let Drawing::Arrow { to, .. } = &p.element(3).unwrap().drawing else {
                    panic!()
                };
                assert_eq!(to.parameter, landing, "{source} {output:?} into {kind}");
                assert!(Graph::from_project(&p).warnings.is_empty());
            }
        }
    }
}

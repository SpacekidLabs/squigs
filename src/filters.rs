//! Filters with character: the LADDER and GRIT models of LPF, HPF, BPF and NOTCH.
//!
//! Both are trapezoidal, so they are tuned exactly. Their feedback runs through a bounded
//! curve and everything else only loses energy: no cutoff movement can make them run away.
use crate::{parser::Kind, units::Join};
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Model {
    #[default]
    Clean,
    Ladder,
    Grit,
}
impl Model {
    pub const ALL: [Self; 3] = [Self::Clean, Self::Ladder, Self::Grit];
    pub fn name(self) -> &'static str {
        match self {
            Self::Clean => "CLEAN",
            Self::Ladder => "LADDER",
            Self::Grit => "GRIT",
        }
    }
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.name() == name)
    }
}

#[derive(Default)]
pub struct Colored {
    model: Model,
    s: [f32; 4],
    join: Join,
}

/// Loop gain from Q: 1, the edge of self-oscillation, is reached at Q 20.
fn loop_gain(q: f32) -> f32 {
    1.25 * q / (q + 5.0)
}
fn soft(x: f32, level: f32) -> f32 {
    level * (x / level).tanh()
}
fn safe(x: f32) -> f32 {
    if x.is_finite() {
        x.clamp(-1.0e6, 1.0e6)
    } else {
        0.0
    }
}

impl Colored {
    pub fn reset(&mut self, model: Model) {
        *self = Self {
            model,
            ..Self::default()
        };
    }
    /// Notes the model in use; true when it has just changed.
    /// The new model starts as if the present input had been there for long.
    pub fn choose(&mut self, model: Model, input: f32, q: f32) -> bool {
        let changed = self.model != model;
        self.model = model;
        if changed {
            let x = safe(input);
            let k = 4.0 * loop_gain(q);
            self.s = if model == Model::Grit {
                [0.0, x, 0.0, 0.0]
            } else {
                [soft(x * (1.0 + 0.5 * k) / (1.0 + k), 2.0); 4]
            };
        }
        changed
    }
    /// Hides the jump of a change of model.
    pub fn join(&mut self, x: f32, changed: bool, rate: f32) -> f32 {
        self.join.process(x, changed, rate)
    }
    /// One sample of the LADDER or GRIT model.
    pub fn process(&mut self, x: f32, kind: Kind, cutoff: f32, q: f32, rate: f32) -> f32 {
        let x = safe(x);
        let g = (PI * cutoff.clamp(0.0, rate * 0.45) / rate).tan();
        if self.model == Model::Grit {
            self.grit(x, kind, g, loop_gain(q))
        } else {
            self.ladder(x, kind, g, loop_gain(q))
        }
    }
    /// Four low-pass poles in a row, the last fed back to the first.
    fn ladder(&mut self, x: f32, kind: Kind, g: f32, gain: f32) -> f32 {
        let k = 4.0 * gain;
        let b = g / (1.0 + g);
        // What the last pole would give for no input.
        let rest = self.s.iter().fold(0.0, |y, s| y * b + s * (1.0 - b));
        // Resonance takes level from the lows; half of it is given back.
        let u = (x * (1.0 + 0.5 * k) - k * rest) / (1.0 + k * b * b * b * b);
        let u = soft(u, 2.0);
        let mut y = [u; 5];
        for (i, s) in self.s.iter_mut().enumerate() {
            let v = (y[i] - *s) * b;
            y[i + 1] = v + *s;
            *s = safe(y[i + 1] + v);
        }
        match kind {
            Kind::Lpf => y[4],
            Kind::Bpf => 4.0 * (y[2] - 2.0 * y[3] + y[4]),
            Kind::Notch => u - 2.0 * y[1] + 2.0 * y[2],
            _ => u - 4.0 * y[1] + 6.0 * y[2] - 4.0 * y[3] + y[4],
        }
    }
    /// Two poles whose resonance distorts first.
    fn grit(&mut self, x: f32, kind: Kind, g: f32, gain: f32) -> f32 {
        // Far past the edge its distortion would pull it flat.
        let k = 2.0 * (gain.min(1.0) + (gain - 1.0).max(0.0) * 0.4);
        let [s0, s1, ..] = self.s;
        let drive = s0 + g * (x - s1);
        let guess = drive / (1.0 + g * (g + 2.0 - k));
        let feedback = soft(k * guess, 1.5);
        let band = (drive + g * feedback) / (1.0 + g * (g + 2.0));
        let low = s1 + g * band;
        self.s[0] = safe(2.0 * band - s0);
        self.s[1] = safe(2.0 * low - s1);
        let high = x - 2.0 * band + feedback - low;
        match kind {
            Kind::Lpf => low,
            Kind::Bpf => band,
            Kind::Notch => high + low,
            _ => high,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{audio::Engine, graph::Graph, model::*, parser::Param};
    use std::f32::consts::TAU;

    fn patch(labels: &[&str], routes: &[(usize, usize, Option<Param>, f32)]) -> Engine {
        let wires: Vec<_> = routes
            .iter()
            .map(|&(a, b, param, amount)| {
                let mapping = Mapping::Linear;
                (a, crate::parser::Output::Main, b, param, amount, mapping)
            })
            .collect();
        let blocks: Vec<_> = labels.iter().map(|l| (*l, 0.0, 0.0)).collect();
        let p = crate::recipes::assemble(&blocks, &wires);
        let graph = Graph::from_project(&p);
        assert!(graph.warnings.is_empty());
        Engine::new(&graph, 48_000.0)
    }
    /// Level of one label after a warm-up, with the input at `hz`.
    fn level(filter: &str, hz: f32) -> f32 {
        let osc = format!("OSC\n{hz} Hz\nAMP 0.05");
        let mut e = patch(&[&osc, filter], &[(0, 1, None, 1.0)]);
        for _ in 0..24_000 {
            e.sample_stereo(true, false);
        }
        let power: f32 = (0..24_000)
            .map(|_| {
                e.sample_stereo(true, false);
                e.value(2).unwrap().powi(2)
            })
            .sum();
        (power / 12_000.0).sqrt() / 0.05
    }
    #[test]
    fn the_models_pass_and_reject_what_their_kind_says() {
        for model in ["LADDER", "GRIT"] {
            let at = |kind: &str, hz| level(&format!("{kind}\n1000 Hz\nQ 0.7\nMODEL {model}"), hz);
            assert!(
                at("LPF", 60.0) > 0.7 && at("LPF", 10_000.0) < 0.06,
                "{model}"
            );
            assert!(
                at("HPF", 60.0) < 0.06 && at("HPF", 12_000.0) > 0.6,
                "{model}"
            );
            assert!(at("BPF", 1000.0) > 0.4, "{model}");
            assert!(
                at("BPF", 30.0) < 0.1 && at("BPF", 18_000.0) < 0.15,
                "{model}"
            );
            assert!(
                at("NOTCH", 60.0) > 0.7 && at("NOTCH", 15_000.0) > 0.6,
                "{model}"
            );
        }
        assert!(level("NOTCH\n1000 Hz\nQ 0.7\nMODEL GRIT", 1000.0) < 0.02);
        // Twice the poles: the ladder falls twice as fast.
        let ladder = level("LPF\n500 Hz\nQ 0.7\nMODEL LADDER", 6000.0);
        let grit = level("LPF\n500 Hz\nQ 0.7\nMODEL GRIT", 6000.0);
        assert!(ladder < grit * 0.1, "{ladder} {grit}");
    }

    #[test]
    fn self_oscillation_is_stable_and_in_tune() {
        for rate in [44_100.0, 96_000.0] {
            for model in ["LADDER", "GRIT"] {
                for hz in [55.0f64, 440.0, 1000.0, 5000.0] {
                    let label = format!("LPF\n{hz} Hz\nQ 60\nMODEL {model}");
                    let p = crate::recipes::assemble(
                        &[("DC\nVALUE 0.01", 0.0, 0.0), (&label, 0.0, 0.0)],
                        &[crate::recipes::audio(0, 1)],
                    );
                    let mut e = Engine::new(&Graph::from_project(&p), rate);
                    let mut out = vec![];
                    for _ in 0..rate as usize * 4 {
                        e.sample_stereo(true, false);
                        out.push(e.value(2).unwrap());
                    }
                    let end = &out[rate as usize * 2..];
                    let mean = end.iter().sum::<f32>() / end.len() as f32;
                    // Frequency from the first and last interpolated rising crossing.
                    let crossings: Vec<f64> = end
                        .windows(2)
                        .enumerate()
                        .filter(|(_, w)| w[0] < mean && w[1] >= mean)
                        .map(|(i, w)| i as f64 + ((mean - w[0]) / (w[1] - w[0])) as f64)
                        .collect();
                    let found = (crossings.len() - 1) as f64 * rate as f64
                        / (crossings.last().unwrap() - crossings[0]);
                    let cents = 1200.0 * (found / hz).log2();
                    assert!(
                        cents.abs() < 3.0,
                        "{model} {hz} Hz at {rate}: {cents} cents"
                    );
                    let peak = |x: &[f32]| x.iter().fold(0.0f32, |m, x| m.max((x - mean).abs()));
                    let (early, late) = (peak(&end[..end.len() / 2]), peak(&end[end.len() / 2..]));
                    assert!((0.1..1.5).contains(&late), "{model} {hz}: {late}");
                    assert!((early / late - 1.0).abs() < 0.02, "{model}: level drifts");
                }
            }
        }
    }

    #[test]
    fn audio_rate_cutoff_stays_stable() {
        for kind in ["LPF", "HPF", "BPF", "NOTCH"] {
            for model in ["CLEAN", "LADDER", "GRIT"] {
                for q in ["0.1", "8", "100"] {
                    let filter = format!("{kind}\n3000 Hz\nQ {q}\nMODEL {model}");
                    let mut e = patch(
                        &[
                            "NOISE\nAMP 1",
                            "OSC\n7111 Hz\nAMP 1",
                            &filter,
                            "NOISE\nAMP 1",
                        ],
                        &[
                            (0, 2, None, 4.0),
                            (1, 2, Some(Param::Cutoff), 9000.0),
                            (3, 2, Some(Param::Cutoff), 9000.0),
                        ],
                    );
                    let mut peak = 0.0f32;
                    for _ in 0..96_000 {
                        e.sample_stereo(true, false);
                        let x = e.value(3).unwrap();
                        assert!(x.is_finite());
                        peak = peak.max(x.abs());
                    }
                    // The clean filter at Q 100 really is that resonant.
                    let bound = if model == "CLEAN" { 5000.0 } else { 60.0 };
                    assert!(peak > 0.05 && peak < bound, "{kind} {model} Q {q}: {peak}");
                }
            }
        }
    }

    #[test]
    fn clean_is_the_default_and_unknown_models_are_ignored() {
        use super::Model;
        for label in [
            "LPF",
            "LPF\nMODEL",
            "LPF\nMODEL SOMETHING",
            "LPF\nMODEL CLEAN",
        ] {
            assert_eq!(crate::parser::parse(label).unwrap().model, Model::Clean);
        }
        let m = crate::parser::parse("HPF\nmodel: ladder").unwrap();
        assert_eq!(m.model, Model::Ladder);
    }

    #[test]
    fn changing_the_model_does_not_click() {
        let m = |model: &str| format!("LPF\n2000 Hz\nQ 2\nMODEL {model}");
        let mut e = patch(&["OSC\n110 Hz\nAMP 0.8", &m("CLEAN")], &[(0, 1, None, 1.0)]);
        let mut last = 0.0f32;
        let limit = TAU * 110.0 / 48_000.0 * 0.8 * 5.0;
        for model in ["CLEAN", "LADDER", "GRIT", "CLEAN"] {
            let mut next = patch(&["OSC\n110 Hz\nAMP 0.8", &m(model)], &[(0, 1, None, 1.0)]);
            next.inherit(&mut e);
            e = next;
            for i in 0..5077 {
                e.sample_stereo(true, false);
                let x = e.value(2).unwrap();
                if i > 2000 || model != "CLEAN" {
                    assert!((x - last).abs() < limit, "{model}: {}", (x - last).abs());
                }
                last = x;
            }
        }
    }
}

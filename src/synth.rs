//! SYNTH: an oscillator, a filter and an envelope in one box.
use crate::{
    filters::{Colored, Model},
    parser::{Kind, Module},
    units::oscillator,
};

/// How far Depth 1 opens the filter.
const OCTAVES: f32 = 6.0;

#[derive(Default)]
pub struct Synth {
    phase: f32,
    weights: Option<[f32; 3]>,
    envelope: Adsr,
    level: f32,
    filter: Colored,
}

#[derive(Default)]
pub struct Adsr {
    value: f32,
    gate: bool,
    stage: u8,
    step: f32,
}
impl Adsr {
    /// True in `started` at each new note. It starts from where the last one left off.
    pub fn process(&mut self, gate: bool, m: &Module, rate: f32) -> (f32, bool) {
        let started = gate && !self.gate;
        if started {
            self.stage = 1;
        } else if !gate && self.gate {
            self.stage = 3;
            self.step = self.value;
        }
        self.gate = gate;
        match self.stage {
            1 => {
                self.value += 1.0 / (m.attack * rate);
                if self.value >= 1.0 {
                    self.value = 1.0;
                    self.stage = 2;
                }
            }
            // Towards Sustain, also when Sustain moves.
            2 => {
                let step = 1.0 / (m.decay * rate);
                self.value += (m.sustain - self.value).clamp(-step, step);
            }
            3 => {
                self.value = (self.value - self.step / (m.release * rate)).max(0.0);
                if self.value == 0.0 {
                    self.stage = 0;
                }
            }
            _ => self.value = 0.0,
        }
        (self.value, started)
    }
    pub fn idle(&self) -> bool {
        self.stage == 0
    }
}

impl Synth {
    /// `m.gate` holds the gate that applies.
    pub fn process(&mut self, m: &Module, rate: f32) -> f32 {
        let (envelope, started) = self.envelope.process(m.gate >= 0.5, m, rate);
        let velocity = m.velocity.clamp(0.0, 1.0);
        if started && envelope * self.level < 1.0e-4 {
            self.level = velocity;
        }
        // A louder or softer note over a sounding one glides to its level.
        self.level += (velocity - self.level) * (1.0 - (-1.0 / (0.005 * rate)).exp());
        let step = m.frequency.clamp(-rate * 0.45, rate * 0.45) / rate;
        let width = 0.02 + 0.96 * m.width.clamp(0.0, 1.0);
        let weights = self.weights.get_or_insert_with(|| {
            let mut weights = [0.0; 3];
            weights[m.wave as usize] = 1.0;
            weights
        });
        let k = 1.0 - (-1.0 / (0.015 * rate)).exp();
        let mut x = 0.0;
        for (i, (weight, wave)) in weights
            .iter_mut()
            .zip(oscillator(self.phase, step.abs(), width))
            .enumerate()
        {
            *weight += k * ((m.wave as usize == i) as u8 as f32 - *weight);
            x += wave * *weight;
        }
        self.phase = (self.phase + step).rem_euclid(1.0);
        if self.envelope.idle() {
            return 0.0;
        }
        let octaves = m.depth.clamp(0.0, 1.0) * OCTAVES * envelope;
        let cutoff = (m.cutoff * octaves.exp2()).clamp(0.0, 20_000.0);
        self.filter.choose(Model::Ladder, x, m.resonance);
        let x = self.filter.process(x, Kind::Lpf, cutoff, m.resonance, rate);
        x * envelope * self.level * m.amplitude
    }
}

#[cfg(test)]
mod tests {
    use crate::{audio::Engine, graph, model::*, parser, parser::*, units::Unit};

    fn wire(p: &mut Project, from: Id, output: Output, to: Id) -> Id {
        let end = |id, output| Endpoint {
            position: [0.0; 2],
            attached: Some(id),
            output,
            parameter: None,
        };
        let drawing = Drawing::Arrow {
            from: end(from, output),
            to: end(to, Output::Main),
        };
        let id = p.add(drawing, INK);
        graph::interpret_new_connection(p, id);
        id
    }
    fn landed(p: &Project, id: Id) -> (Option<Param>, f32, Mapping) {
        let e = p.element(id).unwrap();
        let Drawing::Arrow { to, .. } = &e.drawing else {
            panic!()
        };
        (to.parameter, e.amount, e.mapping)
    }

    #[test]
    fn a_keyboard_plays_it_with_two_cables_dropped_on_the_body() {
        let blocks = [
            ("KEYBOARD\nNOTE 69\nGATE 0", 0.0, 0.0),
            ("SYNTH\nSUSTAIN 1", 1.0, 0.0),
            ("OUT", 2.0, 0.0),
        ];
        let mut p = crate::recipes::assemble(&blocks, &[]);
        let pitch = wire(&mut p, 1, Output::Main, 2);
        let gate = wire(&mut p, 1, Output::Gate, 2);
        wire(&mut p, 2, Output::Main, 3);
        assert_eq!(
            landed(&p, pitch),
            (Some(Param::Frequency), 1.0, Mapping::Replace)
        );
        assert_eq!(landed(&p, gate).0, Some(Param::Gate));
        let mut e = Engine::new(&graph::Graph::from_project(&p), 48_000.0);
        let run = |e: &mut Engine| -> Vec<f32> {
            (0..24_000)
                .map(|_| e.sample_stereo(true, false)[0])
                .collect()
        };
        assert!(run(&mut e).iter().all(|x| x.abs() < 1.0e-6));
        let mut held = p.clone();
        Param::Gate.write(held.element_mut(1).unwrap().text_mut().unwrap(), 1.0);
        let mut next = Engine::new(&graph::Graph::from_project(&held), 48_000.0);
        next.inherit(&mut e);
        run(&mut next);
        let out = run(&mut next);
        let crossings = out.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        assert!(
            (219..=221).contains(&crossings),
            "A4 for half a second: {crossings}"
        );
        let mut off = Engine::new(&graph::Graph::from_project(&p), 48_000.0);
        off.inherit(&mut next);
        run(&mut off);
        assert!(run(&mut off).iter().all(|x| x.abs() < 1.0e-4), "released");
    }

    #[test]
    fn sequencers_and_clocks_land_where_they_belong() {
        for (source, output, param) in [
            ("PIANO ROLL", Output::Voice1Pitch, Param::Frequency),
            ("PIANO ROLL", Output::Voice1Gate, Param::Gate),
            ("CLOCK", Output::Main, Param::Gate),
            ("NOTE SEQUENCER", Output::Main, Param::Frequency),
            ("NOTE SEQUENCER", Output::Gate, Param::Gate),
            ("LFO", Output::Main, Param::Cutoff),
        ] {
            let mut p = crate::recipes::assemble(&[(source, 0.0, 0.0), ("SYNTH", 1.0, 0.0)], &[]);
            let id = wire(&mut p, 1, output, 2);
            assert_eq!(landed(&p, id).0, Some(param), "{source} {output:?}");
        }
    }

    #[test]
    fn the_main_settings_can_be_controlled_from_outside() {
        for param in [
            Param::Gate,
            Param::Velocity,
            Param::Frequency,
            Param::Width,
            Param::Cutoff,
            Param::Resonance,
            Param::Depth,
            Param::Attack,
            Param::Decay,
            Param::Sustain,
            Param::Release,
            Param::Amplitude,
        ] {
            assert!(Kind::Synth.parameters().contains(&param));
            let play = |value: f32| -> Vec<f32> {
                let dc = format!("DC\nVALUE {value}");
                let p = crate::recipes::assemble(
                    &[
                        ("CLOCK\nBPM 480", 0.0, 0.0),
                        (&dc, 0.0, 0.0),
                        ("SYNTH\nSQUARE\nATTACK 5 ms\nDECAY 10 ms", 1.0, 0.0),
                    ],
                    &[
                        crate::recipes::control(
                            0,
                            2,
                            Param::Gate,
                            (param != Param::Gate) as u8 as f32,
                        ),
                        (1, Output::Main, 2, Some(param), 1.0, Mapping::Replace),
                    ],
                );
                let mut e = Engine::new(&graph::Graph::from_project(&p), 48_000.0);
                (0..24_000)
                    .map(|_| {
                        e.sample_stereo(true, false);
                        e.value(3).unwrap()
                    })
                    .collect()
            };
            let (low, high) = match param {
                Param::Frequency | Param::Cutoff => (200.0, 900.0),
                Param::Resonance => (0.5, 10.0),
                _ => (0.0, 0.7),
            };
            let (low, high) = (play(low), play(high));
            let change: f32 = low.iter().zip(&high).map(|(a, b)| (a - b).abs()).sum();
            assert!(change > 1.0, "{param:?} changes nothing");
        }
    }

    #[test]
    fn repeated_notes_do_not_click() {
        let m = |gate: f32, velocity: f32| {
            let mut m = parser::parse("SYNTH\nSINE\n100 Hz\nATTACK 10 ms\nRELEASE 50 ms").unwrap();
            m.gate = gate;
            m.velocity = velocity;
            m.amplitude = 1.0;
            m
        };
        let mut unit = Unit::new(Kind::Synth, 48_000.0, 1).unwrap();
        let mut last = 0.0f32;
        for note in 0..40 {
            for i in 0..1500 {
                let on = i > 333;
                let x = unit.process(
                    0.0,
                    &m(on as u8 as f32, [1.0, 0.2][note % 2]),
                    48_000.0,
                    &mut [0.0; OUTPUTS],
                );
                assert!((x - last).abs() < 0.04, "{}", (x - last).abs());
                last = x;
            }
        }
    }
}

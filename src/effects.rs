//! Mono effects with all delay storage allocated while preparing the graph.
use crate::parser::{Kind, Module};
use std::f32::consts::{PI, TAU};

fn finite(x: f32) -> f32 {
    if x.is_finite() {
        x
    } else {
        0.0
    }
}

struct Delay {
    data: Vec<f32>,
    cursor: usize,
    low: f32,
}
impl Delay {
    fn new(samples: usize) -> Self {
        Self {
            data: vec![0.0; samples.max(2)],
            cursor: 0,
            low: 0.0,
        }
    }
    fn tap(&self, samples: f32) -> f32 {
        let position = (self.cursor as f32 - samples.clamp(1.0, (self.data.len() - 1) as f32))
            .rem_euclid(self.data.len() as f32);
        // A position just below zero can round up to the length itself.
        let index = position as usize % self.data.len();
        let fraction = position.fract();
        self.data[index] * (1.0 - fraction) + self.data[(index + 1) % self.data.len()] * fraction
    }
    fn push(&mut self, x: f32) {
        self.data[self.cursor] = finite(x);
        self.cursor = (self.cursor + 1) % self.data.len();
    }
}

pub(crate) struct Effect {
    phase: f32,
    stages: [[f32; 2]; 4],
    last: f32,
    lines: Vec<Delay>,
}
impl Effect {
    pub(crate) fn new(kind: Kind, rate: f32) -> Option<Self> {
        let lines = match kind {
            Kind::Phaser => vec![],
            Kind::Flanger | Kind::Chorus => vec![Delay::new((rate * 0.101) as usize + 2)],
            Kind::Reverb => [0.0297, 0.0371, 0.0411, 0.0437, 0.005, 0.0017]
                .iter()
                .map(|seconds| Delay::new((rate * seconds).round() as usize))
                .collect(),
            _ => return None,
        };
        Some(Self {
            phase: 0.0,
            stages: [[0.0; 2]; 4],
            last: 0.0,
            lines,
        })
    }
    pub(crate) fn reset(&mut self) {
        self.phase = 0.0;
        self.stages = [[0.0; 2]; 4];
        self.last = 0.0;
        for line in &mut self.lines {
            line.data.fill(0.0);
            line.cursor = 0;
            line.low = 0.0;
        }
    }
    pub(crate) fn process(&mut self, input: f32, m: &Module, rate: f32) -> f32 {
        let depth = m.depth.clamp(0.0, 1.0);
        let feedback = m.feedback.clamp(-0.95, 0.95);
        let wet = match m.kind {
            Kind::Phaser => {
                let cutoff = (m.cutoff * 2.0_f32.powf(3.0 * depth * (TAU * self.phase).sin()))
                    .clamp(1.0, rate * 0.45);
                let g = (PI * cutoff / rate).tan();
                let a = (g - 1.0) / (g + 1.0);
                let mut x = finite(input + feedback * self.last);
                for stage in &mut self.stages {
                    let y = finite(a * x + stage[0] - a * stage[1]);
                    *stage = [x, y];
                    x = y;
                }
                self.last = x;
                x
            }
            Kind::Flanger | Kind::Chorus => {
                let chorus = m.kind == Kind::Chorus;
                let base = if chorus {
                    m.time.clamp(0.005, 0.05)
                } else {
                    m.time.clamp(0.0001, 0.02)
                };
                let voices = if chorus { 3 } else { 1 };
                let line = &mut self.lines[0];
                let mut sum = 0.0;
                for voice in 0..voices {
                    // Offset both phase and center delay to keep chorus voices distinct.
                    let phase = self.phase + voice as f32 / 3.0;
                    let center = base * (1.0 + voice as f32 * 0.12);
                    let excursion = base * depth * if chorus { 0.35 } else { 0.95 };
                    sum += line.tap((center + excursion * (TAU * phase).sin()) * rate);
                }
                let wet = sum / voices as f32;
                line.push(input + wet * feedback);
                wet
            }
            Kind::Reverb => {
                // Parallel damped combs, then two true all-pass diffusers.
                // Release specifies the nominal low-frequency 60 dB decay time.
                let decay = m.release.clamp(0.05, 10.0);
                let damping = 1.0 - (-TAU * m.cutoff.clamp(1.0, rate * 0.45) / rate).exp();
                let mut sum = 0.0;
                for line in &mut self.lines[..4] {
                    let delayed = line.data[line.cursor];
                    line.low = finite(line.low + damping * (delayed - line.low));
                    let gain = 10.0_f32.powf(-3.0 * line.data.len() as f32 / (rate * decay));
                    line.push(input + line.low * gain);
                    sum += delayed * 0.25;
                }
                for line in &mut self.lines[4..] {
                    let delayed = line.data[line.cursor];
                    let y = delayed - 0.5 * sum;
                    line.push(sum + 0.5 * y);
                    sum = y;
                }
                sum
            }
            _ => input,
        };
        self.phase =
            (self.phase + m.frequency.clamp(-rate * 0.45, rate * 0.45) / rate).rem_euclid(1.0);
        finite((input * (1.0 - m.mix) + wet * m.mix) * m.amplitude)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const KINDS: [Kind; 4] = [Kind::Phaser, Kind::Flanger, Kind::Chorus, Kind::Reverb];

    #[test]
    fn a_delay_position_that_rounds_up_to_the_length_is_read_safely() {
        let mut line = Delay::new(4850);
        line.cursor = 2000;
        // 2000 - 2000.0001 is negative by less than the rounding of 4850.
        assert_eq!(line.tap(f32::from_bits(2000f32.to_bits() + 1)), 0.0);
    }

    #[test]
    fn dry_mix_is_exact_and_silence_stays_silent_at_multiple_rates() {
        for rate in [8000.0, 44100.0, 48000.0, 96000.0] {
            for kind in KINDS {
                let mut m = Module::new(kind);
                let mut fx = Effect::new(kind, rate).unwrap();
                for _ in 0..1000 {
                    assert_eq!(fx.process(0.0, &m, rate), 0.0);
                }
                m.mix = 0.0;
                m.amplitude = -0.5;
                for n in 0..1000 {
                    let input = (n as f32 * 0.3).sin();
                    assert_eq!(fx.process(input, &m, rate), input * -0.5);
                }
            }
        }
    }

    fn impulse_energy(kind: Kind, release: f32, rate: f32) -> [f32; 3] {
        let mut m = Module::new(kind);
        m.mix = 1.0;
        m.release = release;
        let mut fx = Effect::new(kind, rate).unwrap();
        let mut energy = [0.0; 3];
        for n in 0..(rate * 3.0) as usize {
            let y = fx.process(if n == 0 { 1.0 } else { 0.0 }, &m, rate);
            assert!(y.is_finite() && y.abs() < 10.0);
            energy[(n as f32 / rate) as usize] += y * y;
        }
        energy
    }

    #[test]
    fn reverb_has_a_decaying_tail_and_release_changes_its_duration() {
        for rate in [44100.0, 48000.0, 96000.0] {
            let short = impulse_energy(Kind::Reverb, 0.2, rate);
            let long = impulse_energy(Kind::Reverb, 2.0, rate);
            assert!(long[0] > long[1] && long[1] > long[2]);
            assert!(long[1] > 1e-7 && long[1] > short[1] * 100.0);
        }
    }

    #[test]
    fn modulated_effects_change_audio_and_depth_changes_the_result() {
        for kind in [Kind::Phaser, Kind::Flanger, Kind::Chorus] {
            let mut m = Module::new(kind);
            let mut still = m.clone();
            still.depth = 0.0;
            let mut a = Effect::new(kind, 48000.0).unwrap();
            let mut b = Effect::new(kind, 48000.0).unwrap();
            m.frequency = 2.0;
            still.frequency = 2.0;
            let mut difference = 0.0;
            let mut dry_difference = 0.0;
            for n in 0..48000 {
                let input = (TAU * 330.0 * n as f32 / 48000.0).sin() * 0.3;
                let wet = a.process(input, &m, 48000.0);
                difference += (wet - b.process(input, &still, 48000.0)).powi(2);
                dry_difference += (wet - input).powi(2);
            }
            assert!(difference > 1.0, "{kind:?}");
            assert!(dry_difference > 1.0, "{kind:?}");
        }
    }

    #[test]
    fn extreme_modulation_is_bounded_and_feedback_can_be_negative() {
        for kind in KINDS {
            let mut m = Module::new(kind);
            let mut fx = Effect::new(kind, 48000.0).unwrap();
            for n in 0..48000 {
                m.feedback = if n % 2 == 0 { -100.0 } else { 100.0 };
                m.time = if n % 2 == 0 { -1.0 } else { 2.0 };
                m.depth = 20.0;
                m.cutoff = 100000.0;
                let y = fx.process(if n == 0 { 1.0 } else { 0.0 }, &m, 48000.0);
                assert!(y.is_finite() && y.abs() < 100.0, "{kind:?}: {y}");
            }
        }
    }
}

//! Sample instruments. The engine plays the sides of stereo files one by one. Source decoding is off-thread; playback allocates nothing.
use crate::{
    media::{Content, Prepared},
    parser::{Kind, Module, Output, OUTPUTS},
};

const MAX_GRAINS: usize = 32;
#[derive(Clone, Copy, Default)]
struct Grain {
    position: f64,
    step: f64,
    age: u32,
    duration: u32,
}

#[derive(Clone)]
pub struct Player {
    position: f64,
    initialized: bool,
    active: bool,
    trigger: bool,
    reset: bool,
    trigger_mode: bool,
    countdown: f32,
    grains: [Grain; MAX_GRAINS],
    noise: u32,
}
impl Default for Player {
    fn default() -> Self {
        Self {
            position: 0.0,
            initialized: false,
            active: false,
            trigger: false,
            reset: false,
            trigger_mode: false,
            countdown: 0.0,
            grains: [Grain::default(); MAX_GRAINS],
            noise: 1,
        }
    }
}
fn read(samples: &[f32], at: f64) -> f32 {
    let at = at.clamp(0.0, (samples.len() - 1) as f64);
    let i = at as usize;
    samples[i] + (samples[(i + 1).min(samples.len() - 1)] - samples[i]) * at.fract() as f32
}
impl Player {
    pub fn process(
        &mut self,
        data: &Prepared,
        m: &Module,
        rate: f32,
        playing: bool,
        triggered: bool,
    ) -> [f32; OUTPUTS] {
        let mut ports = [0.0; OUTPUTS];
        let Content::Audio {
            samples,
            rate: source_rate,
        } = &data.content
        else {
            return ports;
        };
        if samples.is_empty() || !playing {
            return ports;
        }
        let granular = m.kind == Kind::Granular;
        let len = samples.len() as f64;
        let start = if granular {
            0.0
        } else {
            (m.position.clamp(0.0, 1.0) as f64 * len).min(len - 1.0)
        };
        let end = if granular {
            len
        } else {
            (m.end_position.clamp(0.0, 1.0) as f64 * len).clamp(start + 1.0, len)
        };
        let edge = m.trigger >= 0.5 && !self.trigger;
        let reset = m.reset >= 0.5 && !self.reset;
        self.trigger = m.trigger >= 0.5;
        self.reset = m.reset >= 0.5;
        if !self.initialized || triggered != self.trigger_mode || edge || reset {
            self.active = !triggered || edge || reset;
            self.position = if granular {
                0.0
            } else if m.speed < 0.0 {
                end - 1.0
            } else {
                start
            };
            self.countdown = 0.0;
            self.grains.fill(Grain::default());
            self.trigger_mode = triggered;
            self.initialized = true;
        }
        let pitch = 2.0_f64.powf(m.semitones.clamp(-48.0, 48.0) as f64 / 12.0);
        let speed = m.speed.clamp(-16.0, 16.0) as f64;
        let ratio = *source_rate as f64 / rate as f64;
        if granular {
            let center = (m.position.clamp(0.0, 1.0) as f64 + self.position).rem_euclid(1.0);
            ports[Output::Phase as usize] = center as f32;
            if self.active && m.gate >= 0.5 {
                if self.countdown <= 0.0 {
                    if let Some(grain) = self.grains.iter_mut().find(|g| g.duration == 0) {
                        self.noise ^= self.noise << 13;
                        self.noise ^= self.noise >> 17;
                        self.noise ^= self.noise << 5;
                        let jitter = self.noise as f64 / u32::MAX as f64 - 0.5;
                        *grain = Grain {
                            position: (center + jitter * m.spread.clamp(0.0, 1.0) as f64)
                                .rem_euclid(1.0)
                                * len,
                            step: ratio * pitch,
                            age: 0,
                            duration: (m.grain_size.clamp(0.005, 0.5) * rate).round().max(2.0)
                                as u32,
                        };
                    }
                    self.countdown += rate / m.density.clamp(1.0, 100.0);
                }
                self.countdown -= 1.0;
            }
            let mut sum = 0.0;
            let mut weights = 0.0;
            for grain in &mut self.grains {
                if grain.duration == 0 {
                    continue;
                }
                let phase = grain.age as f32 / (grain.duration - 1) as f32;
                let window = 0.5 - 0.5 * (std::f32::consts::TAU * phase).cos();
                sum += read(samples, grain.position.rem_euclid(len)) * window;
                weights += window;
                grain.position += grain.step;
                grain.age += 1;
                if grain.age >= grain.duration {
                    grain.duration = 0;
                }
            }
            ports[0] = sum / weights.max(1.0) * m.amplitude;
            if self.active {
                let next = self.position + speed * ratio / len;
                let raw = m.position.clamp(0.0, 1.0) as f64 + next;
                // Written out because !contains() would also be true for NaN.
                #[allow(clippy::manual_range_contains)]
                let outside = raw >= 1.0 || raw < 0.0;
                if speed != 0.0 && outside {
                    ports[Output::End as usize] = 1.0;
                    if m.looping < 0.5 {
                        self.active = false;
                    }
                }
                self.position = if m.looping >= 0.5 {
                    raw.rem_euclid(1.0) - m.position.clamp(0.0, 1.0) as f64
                } else {
                    next
                };
            }
        } else {
            self.position = self.position.clamp(start, end - 1.0);
            ports[Output::Phase as usize] = (self.position / len) as f32;
            if self.active {
                ports[0] = read(samples, self.position) * m.amplitude;
                let next = self.position + speed * pitch * ratio;
                if next >= end || next < start {
                    ports[Output::End as usize] = 1.0;
                    if m.looping >= 0.5 {
                        self.position = start + (next - start).rem_euclid(end - start);
                    } else {
                        self.active = false;
                    }
                } else {
                    self.position = next;
                }
            }
        }
        ports[Output::Envelope as usize] = ports[0].abs();
        ports
    }
}

/// A self-contained example: no external recordings or paths are required.
pub fn demo_project() -> crate::model::Project {
    use crate::model::{Drawing, Endpoint, Project, INK};
    use crate::parser::Param;
    let mut bytes = std::io::Cursor::new(Vec::new());
    {
        let mut wav = hound::WavWriter::new(
            &mut bytes,
            hound::WavSpec {
                channels: 1,
                sample_rate: 24000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .unwrap();
        for i in 0..36000 {
            let t = i as f32 / 24000.0;
            let segment = (t * 4.0) as usize;
            let hz = [130.81, 164.81, 196.0, 261.63, 196.0, 164.81][segment.min(5)];
            let env = (-(t % 0.25) * 16.0).exp() * (t * 200.0).min(1.0);
            let sample = ((std::f32::consts::TAU * hz * t).sin()
                + 0.25 * (std::f32::consts::TAU * hz * 2.0 * t).sin())
                * env
                * 0.5;
            wav.write_sample((sample * 32767.0) as i16).unwrap();
        }
        wav.finalize().unwrap();
    }
    let asset = crate::media::Asset::from_bytes(
        "Plucked phrase.wav".into(),
        "Generated Squigs demo".into(),
        bytes.into_inner(),
    )
    .unwrap();
    let mut project = Project::empty();
    project.title = "Samples & grain clouds".into();
    let mut node = |text: &str, position, size| {
        project.add(
            Drawing::Rectangle {
                text: text.into(),
                position,
                size,
            },
            INK,
        )
    };
    let clock = node("CLOCK\nBPM 60", [80.0, 200.0], [150.0, 96.0]);
    let sampler = node("SAMPLER\nGAIN 0.7\nLOOP 0", [320.0, 350.0], [300.0, 190.0]);
    let granular = node(
        "GRANULAR\nSPEED 0.2\nGRAINSIZE 120 ms\nDENSITY 30\nSEMITONES 12\nSPREAD 0.08\nGAIN 0.5",
        [720.0, 350.0],
        [300.0, 190.0],
    );
    let out = node("OUT\nGAIN 0.5", [1100.0, 500.0], [144.0, 64.0]);
    for id in [sampler, granular] {
        let e = project.element_mut(id).unwrap();
        e.asset = Some(asset.clone());
        e.compact = true;
        e.exposed = Some(if id == sampler {
            vec![
                Param::Trigger,
                Param::Position,
                Param::EndPosition,
                Param::Semitones,
            ]
        } else {
            vec![
                Param::Position,
                Param::GrainSize,
                Param::Density,
                Param::Spread,
            ]
        });
    }
    for (from, to, parameter) in [
        (clock, sampler, Some(Param::Trigger)),
        (sampler, out, None),
        (granular, out, None),
    ] {
        let edge = project.add(
            Drawing::Arrow {
                from: Endpoint {
                    position: [0.0; 2],
                    attached: Some(from),
                    parameter: None,
                    output: Output::Main,
                },
                to: Endpoint {
                    position: [0.0; 2],
                    attached: Some(to),
                    parameter,
                    output: Output::Main,
                },
            },
            INK,
        );
        if parameter.is_some() {
            project.element_mut(edge).unwrap().mapping = crate::model::Mapping::Replace;
        }
    }
    project
}

#[cfg(test)]
mod tests {
    use super::*;
    fn data(samples: Vec<f32>, rate: f32) -> Prepared {
        Prepared {
            key: 1,
            content: Content::Audio { samples, rate },
            notice: None,
            waveform: vec![],
            side: None,
        }
    }
    #[test]
    fn sampler_waits_retriggers_ends_and_plays_region_in_reverse() {
        let data = data(vec![0.1, 0.2, 0.3, 0.4], 1000.0);
        let mut m = Module::new(Kind::Sampler);
        let mut p = Player::default();
        assert_eq!(p.process(&data, &m, 1000.0, true, true)[0], 0.0);
        m.trigger = 1.0;
        for (i, expected) in [0.1, 0.2, 0.3, 0.4].iter().enumerate() {
            let out = p.process(&data, &m, 1000.0, true, true);
            assert_eq!(out[0], *expected);
            assert_eq!(out[Output::End as usize], if i == 3 { 1.0 } else { 0.0 });
        }
        assert_eq!(p.process(&data, &m, 1000.0, true, true)[0], 0.0);
        m.trigger = 0.0;
        p.process(&data, &m, 1000.0, true, true);
        m.trigger = 1.0;
        m.speed = -1.0;
        m.position = 0.25;
        m.end_position = 0.75;
        assert_eq!(p.process(&data, &m, 1000.0, true, true)[0], 0.3);
        assert_eq!(p.process(&data, &m, 1000.0, true, true)[0], 0.2);
        assert_eq!(p.process(&data, &m, 1000.0, true, true)[0], 0.0);
    }
    #[test]
    fn sampler_pitch_rate_conversion_loop_and_pause() {
        let data = data(vec![0.1, 0.2, 0.3, 0.4], 2000.0);
        let mut m = Module::new(Kind::Sampler);
        m.looping = 1.0;
        m.semitones = -12.0;
        let mut p = Player::default();
        assert_eq!(p.process(&data, &m, 1000.0, true, false)[0], 0.1);
        assert_eq!(p.process(&data, &m, 1000.0, false, false)[0], 0.0);
        for expected in [0.2, 0.3, 0.4, 0.1] {
            assert_eq!(p.process(&data, &m, 1000.0, true, false)[0], expected);
        }
    }
    #[test]
    fn granular_windows_gate_tails_and_extreme_overlap_are_bounded() {
        let data = data(vec![1.0; 1000], 1000.0);
        let mut m = Module::new(Kind::Granular);
        m.speed = 0.0;
        m.grain_size = 0.5;
        m.density = 100.0;
        m.spread = 1.0;
        let mut p = Player::default();
        assert_eq!(p.process(&data, &m, 1000.0, true, false)[0], 0.0);
        let mut peak = 0.0_f32;
        for _ in 0..2000 {
            let out = p.process(&data, &m, 1000.0, true, false)[0];
            assert!((0.0..=1.00001).contains(&out));
            peak = peak.max(out);
        }
        assert!(peak > 0.9);
        m.gate = 0.0;
        for _ in 0..500 {
            p.process(&data, &m, 1000.0, true, false);
        }
        assert_eq!(p.process(&data, &m, 1000.0, true, false)[0], 0.0);
    }
    #[test]
    fn granular_pitch_is_independent_of_scan_and_zero_speed_freezes_position() {
        let data = data((0..1000).map(|i| (i as f32 * 0.03).sin()).collect(), 1000.0);
        let mut m = Module::new(Kind::Granular);
        m.spread = 0.0;
        m.speed = 0.5;
        let mut pitched = m.clone();
        pitched.semitones = 12.0;
        let (mut a, mut b) = (Player::default(), Player::default());
        let mut difference = 0.0;
        for _ in 0..500 {
            let x = a.process(&data, &m, 1000.0, true, false);
            let y = b.process(&data, &pitched, 1000.0, true, false);
            assert_eq!(x[Output::Phase as usize], y[Output::Phase as usize]);
            difference += (x[0] - y[0]).abs();
        }
        assert!(difference > 1.0);
        m.speed = 0.0;
        let position = a.position;
        for _ in 0..500 {
            a.process(&data, &m, 1000.0, true, false);
        }
        assert_eq!(a.position, position);
    }

    #[test]
    fn granular_trigger_and_pause_preserve_grain_state() {
        let data = data(vec![1.0; 1000], 1000.0);
        let mut m = Module::new(Kind::Granular);
        let mut p = Player::default();
        for _ in 0..100 {
            assert_eq!(p.process(&data, &m, 1000.0, true, true)[0], 0.0);
        }
        m.trigger = 1.0;
        p.process(&data, &m, 1000.0, true, true);
        assert!(p.process(&data, &m, 1000.0, true, true)[0] > 0.0);
        let pos = p.position;
        let age = p.grains[0].age;
        assert_eq!(p.process(&data, &m, 1000.0, false, true)[0], 0.0);
        assert_eq!(p.position, pos);
        assert_eq!(p.grains[0].age, age);
    }
}

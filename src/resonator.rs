//! Eight independently tuned modes. A damped complex rotation remains stable
//! even when its frequency changes at audio rate; all audio storage is fixed.
use crate::parser::Module;
use std::f32::consts::TAU;

pub const MODES: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mode {
    pub ratio: f32,
    pub level: f32,
    pub decay: f32,
}

pub fn default_modes() -> [Mode; MODES] {
    std::array::from_fn(|i| Mode {
        ratio: (i + 1) as f32,
        level: 1.0 - i as f32 * 0.07,
        decay: 1.0,
    })
}

/// Base ratios are drawn on the canvas; material stretches their spacing.
pub fn frequency(mode: Mode, base: f32, material: f32) -> f32 {
    base.clamp(20.0, 4000.0) * mode.ratio.powf(1.0 + material.clamp(0.0, 1.0) * 0.5)
}

pub fn parse_line(line: &str, modes: &mut [Mode; MODES]) -> bool {
    let mut fields = line.split_whitespace();
    if fields.next() != Some("PARTIAL") {
        return false;
    }
    let parsed = (|| {
        let index = fields.next()?.parse::<usize>().ok()?.checked_sub(1)?;
        let ratio = fields.next()?.parse::<f32>().ok()?;
        let level = fields.next()?.parse::<f32>().ok()?;
        let decay = fields.next()?.parse::<f32>().ok()?;
        (index < MODES && [ratio, level, decay].iter().all(|v| v.is_finite())).then_some((
            index,
            Mode {
                ratio: ratio.clamp(0.25, 16.0),
                level: level.clamp(0.0, 1.0),
                decay: decay.clamp(0.1, 4.0),
            },
        ))
    })();
    if let Some((i, mode)) = parsed {
        modes[i] = mode;
    }
    true
}

pub fn write_modes(text: &mut String, modes: &[Mode; MODES]) {
    let mut lines: Vec<String> = text
        .lines()
        .filter(|line| {
            !line
                .split_whitespace()
                .next()
                .is_some_and(|s| s.eq_ignore_ascii_case("PARTIAL"))
        })
        .map(str::to_owned)
        .collect();
    lines.extend(
        modes
            .iter()
            .enumerate()
            .map(|(i, m)| format!("PARTIAL {} {} {} {}", i + 1, m.ratio, m.level, m.decay)),
    );
    *text = lines.join("\n");
}

fn finite(v: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        0.0
    }
}

pub(crate) struct Bank {
    states: [[f32; 2]; MODES],
    profile: [Mode; MODES],
    reset_high: bool,
}

impl Bank {
    pub(crate) fn new(m: &Module) -> Self {
        Self {
            states: [[0.0; 2]; MODES],
            profile: m.modes,
            reset_high: false,
        }
    }
    pub(crate) fn reset(&mut self, m: &Module) {
        *self = Self::new(m);
    }
    pub(crate) fn process(&mut self, input: f32, m: &Module, rate: f32) -> f32 {
        let reset = m.reset >= 0.5;
        if reset && !self.reset_high {
            self.states.fill([0.0; 2]);
        }
        self.reset_high = reset;
        let brightness = finite(m.brightness).clamp(0.0, 1.0);
        let smoothing = 1.0 - (-1.0 / (0.01 * rate)).exp();
        let mut wet = 0.0;
        for ((state, profile), target) in self.states.iter_mut().zip(&mut self.profile).zip(m.modes)
        {
            profile.ratio += smoothing * (target.ratio - profile.ratio);
            profile.level += smoothing * (target.level - profile.level);
            profile.decay += smoothing * (target.decay - profile.decay);
            let hz = frequency(*profile, finite(m.frequency), finite(m.material));
            // Suppress modes above the usable band instead of folding them back.
            if hz >= rate * 0.45 {
                *state = [0.0; 2];
                continue;
            }
            let seconds = (finite(m.decay).clamp(0.02, 10.0) * profile.decay).clamp(0.002, 40.0);
            let radius = (-std::f32::consts::LN_10 * 3.0 / (seconds * rate)).exp();
            let (sin, cos) = (TAU * hz / rate).sin_cos();
            let real = radius * (cos * state[0] - sin * state[1])
                + (1.0 - radius * radius).sqrt() * finite(input);
            let imag = radius * (sin * state[0] + cos * state[1]);
            *state = [finite(real), finite(imag)];
            let tilt = profile.ratio.max(1.0).powf(-2.0 * (1.0 - brightness));
            let band_fade = ((rate * 0.45 - hz) / (rate * 0.05)).clamp(0.0, 1.0);
            wet += state[0] * profile.level * tilt * band_fade;
        }
        // Each mode uses unit-energy excitation, so noise loudness is nearly
        // independent of decay. A sustained tone at resonance can be amplified.
        // Fixed bank normalization: muting one mode never turns the others up.
        finite(
            (finite(input) * (1.0 - m.mix.clamp(0.0, 1.0))
                + wet / MODES as f32 * m.mix.clamp(0.0, 1.0))
                * m.amplitude,
        )
    }
}

pub fn demo_project() -> crate::model::Project {
    use crate::{
        model::{Drawing, Endpoint, Mapping, Project, INK, MINT},
        parser::{Output, Param},
    };
    let mut p = Project::empty();
    p.title = "Imaginary materials".into();
    p.add(Drawing::Text { position: [80.0, 40.0], text: "Imaginary materials\nPress Play. Drag the peaks to tune and balance the object.\nShift-drag a peak for its decay. Material stretches the overtones.\nTry connecting a sample or TTS to the bank's left edge.".into() }, MINT);
    let mut add = |text: &str, position, size, exposed| {
        let id = p.add(
            Drawing::Rectangle {
                position,
                size,
                text: text.into(),
            },
            INK,
        );
        let e = p.element_mut(id).unwrap();
        e.compact = true;
        e.exposed = Some(exposed);
        id
    };
    let clock = add(
        "CLOCK\nRATE 1.2\nWIDTH 0.035",
        [80.0, 310.0],
        [150.0, 96.0],
        vec![Param::Frequency],
    );
    let noise = add("NOISE\nGAIN 0.8", [80.0, 530.0], [144.0, 64.0], vec![]);
    let gate = add(
        "VCA\nGAIN 0",
        [300.0, 490.0],
        [144.0, 64.0],
        vec![Param::Amplitude],
    );
    let bank = add(
        "MODAL\nFREQ 240\nMATERIAL 0.65\nBRIGHTNESS 0.85\nDECAY 1.5\nGAIN 4",
        [550.0, 340.0],
        [440.0, 250.0],
        vec![
            Param::Frequency,
            Param::Material,
            Param::Brightness,
            Param::Decay,
        ],
    );
    let out = add(
        "OUT\nGAIN 0.8",
        [1130.0, 470.0],
        [144.0, 64.0],
        vec![Param::Amplitude],
    );
    for (from, to, parameter) in [
        (clock, gate, Some(Param::Amplitude)),
        (noise, gate, None),
        (gate, bank, None),
        (bank, out, None),
    ] {
        let id = p.add(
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
            p.element_mut(id).unwrap().mapping = Mapping::Replace;
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        audio::Engine,
        graph::Graph,
        parser::{parse, Kind},
    };

    fn single_mode() -> Module {
        let mut m = Module::new(Kind::Modal);
        m.frequency = 500.0;
        m.decay = 0.4;
        m.brightness = 1.0;
        m.modes.iter_mut().skip(1).for_each(|mode| mode.level = 0.0);
        m
    }

    #[test]
    fn profiles_round_trip_and_bad_modes_do_not_poison_a_project() {
        let m = parse("MODAL\nPARTIAL 1 1.37 0.6 2\nPARTIAL 0 1 1 1\nPARTIAL 9 1 1 1\nPARTIAL 2 NaN 1 1\nPARTIAL 3 100 -4 99").unwrap();
        assert_eq!(
            m.modes[0],
            Mode {
                ratio: 1.37,
                level: 0.6,
                decay: 2.0
            }
        );
        assert_eq!(m.modes[1], default_modes()[1]);
        assert_eq!(
            m.modes[2],
            Mode {
                ratio: 16.0,
                level: 0.0,
                decay: 4.0
            }
        );
        let mut text = "MODAL\nMATERIAL 0.5\nLABEL My bell".to_owned();
        write_modes(&mut text, &m.modes);
        write_modes(&mut text, &m.modes);
        assert_eq!(text.matches("PARTIAL").count(), MODES);
        assert_eq!(parse(&text).unwrap().modes, m.modes);
        assert!(text.contains("LABEL My bell"));
        assert_eq!(parse("RESONATOR").unwrap().kind, Kind::Comb);
        for alias in ["MODAL", "RESONATOR BANK", "KLANK"] {
            assert_eq!(parse(alias).unwrap().kind, Kind::Modal);
        }
        let mut p = demo_project();
        *p.elements
            .iter_mut()
            .find(|e| e.module().is_some_and(|m| m.kind == Kind::Modal))
            .unwrap()
            .text_mut()
            .unwrap() = text;
        let restored = crate::project::decode(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(p, restored);
        assert_eq!(Graph::from_project(&p), Graph::from_project(&restored));
    }

    fn response(rate: f32, hz: f32, m: &Module) -> f32 {
        let mut bank = Bank::new(m);
        let mut energy = 0.0;
        for n in 0..rate as usize {
            let y = bank.process((TAU * hz * n as f32 / rate).sin(), m, rate);
            if n >= rate as usize / 2 {
                energy += y * y;
            }
        }
        (energy / (rate * 0.5)).sqrt()
    }

    #[test]
    fn modes_ring_at_the_requested_frequency_and_material_stretches_them() {
        let mut m = single_mode();
        for rate in [8000.0, 48000.0, 96000.0] {
            let tuned = response(rate, 500.0, &m);
            let radius = (-std::f32::consts::LN_10 * 3.0 / (m.decay * rate)).exp();
            let expected = 0.044194 * ((1.0 + radius) / (1.0 - radius)).sqrt();
            assert!(
                (tuned / expected - 1.0).abs() < 0.02,
                "rate={rate}, rms={tuned}"
            );
            assert!(response(rate, 700.0, &m) < tuned * 0.06);
        }
        m.modes[0].ratio = 2.0;
        m.material = 1.0;
        let stretched = frequency(m.modes[0], m.frequency, m.material);
        assert!(response(48000.0, stretched, &m) > response(48000.0, 1000.0, &m) * 20.0);
        m.modes[0].ratio = 16.0;
        m.frequency = 4000.0;
        assert_eq!(response(8000.0, 500.0, &m), 0.0);
    }

    #[test]
    fn decay_is_a_sixty_db_ring_time_and_reset_clears_the_tail() {
        let mut m = single_mode();
        m.decay = 0.5;
        m.modes[0].decay = 2.0;
        for rate in [8000.0, 48000.0, 96000.0] {
            let mut bank = Bank::new(&m);
            bank.process(1.0, &m, rate);
            let initial = bank.states[0][0];
            for _ in 0..rate as usize {
                bank.process(0.0, &m, rate);
            }
            let amplitude = bank.states[0][0].hypot(bank.states[0][1]);
            assert!((amplitude / initial - 0.001).abs() < 0.00002);
            m.reset = 1.0;
            assert_eq!(bank.process(0.0, &m, rate), 0.0);
            assert!(bank.process(1.0, &m, rate) > 0.0);
            assert_ne!(
                bank.process(0.0, &m, rate),
                0.0,
                "held reset must not clear every sample"
            );
            bank.reset(&m);
            assert_eq!(bank.process(0.0, &m, rate), 0.0);
            m.reset = 0.0;
        }
    }

    #[test]
    fn dry_mix_silence_and_rapid_modulation_are_bounded() {
        let mut m = Module::new(Kind::Modal);
        let mut bank = Bank::new(&m);
        assert_eq!(bank.process(0.0, &m, 48000.0), 0.0);
        m.mix = 0.0;
        m.amplitude = -2.0;
        assert_eq!(bank.process(0.3, &m, 48000.0), -0.6);
        m.mix = 1.0;
        m.amplitude = 1.0;
        for n in 0..48000 {
            m.frequency = if n % 2 == 0 { 20.0 } else { 4000.0 };
            m.material = (n as f32 * 0.3).sin();
            m.decay = if n % 3 == 0 { 0.02 } else { 10.0 };
            m.brightness = 1.0;
            let y = bank.process((n as f32).sin(), &m, 48000.0);
            assert!(y.is_finite() && y.abs() < 10.0);
        }
    }

    #[test]
    fn example_is_audible_and_restarts_identically() {
        let graph = Graph::from_project(&demo_project());
        let mut e = Engine::new(&graph, 48000.0);
        let first: Vec<_> = (0..48000).map(|_| e.sample(true, false)).collect();
        let rms = (first.iter().map(|v| v * v).sum::<f32>() / first.len() as f32).sqrt();
        assert!(rms > 0.005 && rms < 0.5, "demo rms: {rms}");
        e.restart();
        for y in first {
            assert_eq!(e.sample(true, false), y);
        }
    }
}

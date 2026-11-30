//! Sample-accurate sequencing. Pattern storage is immutable and prepared off the audio thread.
use crate::parser::{Kind, Module, Output, OUTPUTS, VOICES, VOICE_OUTPUTS};

pub const CELLS: usize = 256;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueMode {
    Raw,
    Hz,
    Notes,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Pattern {
    pub values: [f32; CELLS],
    pub enabled: [bool; CELLS],
    pub probability: [f32; CELLS],
    pub ratchets: [u8; CELLS],
    pub glide: [f32; CELLS],
    pub count: usize,
    pub mode: ValueMode,
    pub gate_grid: bool,
    pub scale: [bool; 12],
}
impl Default for Pattern {
    fn default() -> Self {
        Self {
            values: std::array::from_fn(|i| (i % 8) as f32 / 7.0),
            enabled: [true; CELLS],
            probability: [1.0; CELLS],
            ratchets: [1; CELLS],
            glide: [0.0; CELLS],
            count: 8,
            mode: ValueMode::Raw,
            gate_grid: false,
            scale: [true; 12],
        }
    }
}
pub fn note_number(text: &str) -> Option<f32> {
    let text = text.to_uppercase();
    let mut chars = text.chars();
    let semitone = match chars.next()? {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let mut tail = chars.as_str();
    let accidental = if tail.starts_with('#') {
        tail = &tail[1..];
        1
    } else if tail.starts_with('B') {
        tail = &tail[1..];
        -1
    } else {
        0
    };
    let octave = tail.parse::<i32>().ok()?;
    Some(((octave + 1) * 12 + semitone + accidental) as f32)
}
pub fn hz(note: f32) -> f32 {
    440.0 * 2.0f32.powf((note.clamp(-120.0, 200.0) - 69.0) / 12.0)
}
pub fn note_name(note: f32) -> String {
    let n = note.round() as i32;
    format!(
        "{}{}",
        ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]
            [n.rem_euclid(12) as usize],
        n.div_euclid(12) - 1
    )
}
pub fn parse_pattern_line(line: &str, m: &mut Module) -> bool {
    let mut words = line.split_whitespace();
    let key = words.next().unwrap_or("");
    if !matches!(
        key,
        "VALUES" | "POINTS" | "MODE" | "GATES" | "PROB" | "RATCHETS" | "GLIDES" | "SCALE"
    ) {
        return false;
    }
    let p = std::sync::Arc::make_mut(&mut m.pattern);
    let tokens: Vec<_> = words
        .flat_map(|w| w.split(','))
        .filter(|w| !w.is_empty())
        .collect();
    match key {
        "MODE" => {
            if p.gate_grid && tokens.first().copied() != Some("GATES") {
                p.enabled.fill(true);
            }
            p.gate_grid = tokens.first().copied() == Some("GATES");
            p.mode = match tokens.first().copied() {
                Some("NOTES") => ValueMode::Notes,
                Some("HZ") => ValueMode::Hz,
                _ => ValueMode::Raw,
            }
        }
        "SCALE" => {
            p.scale = [false; 12];
            let intervals: &[usize] = match tokens.first().copied() {
                Some("MAJOR") => &[0, 2, 4, 5, 7, 9, 11],
                Some("MINOR") => &[0, 2, 3, 5, 7, 8, 10],
                Some("PENTATONIC") => &[0, 2, 4, 7, 9],
                _ => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
            };
            for &i in intervals {
                p.scale[i] = true;
            }
        }
        _ => {
            let limit = if m.kind == Kind::Curve { CELLS } else { 32 };
            let count = tokens.len().min(limit);
            if key == "VALUES" {
                p.gate_grid = false;
            }
            if key == "GATES" && p.gate_grid && count > 0 {
                p.count = count;
                m.length = count as f32;
            }
            for (i, token) in tokens.iter().take(limit).enumerate() {
                if matches!(key, "VALUES" | "POINTS") && *token == "-" {
                    p.enabled[i] = false;
                    p.values[i] = if i > 0 { p.values[i - 1] } else { 0.0 };
                    continue;
                }
                let note = if key == "VALUES" {
                    note_number(token)
                } else {
                    None
                };
                let Some(value) = note
                    .or_else(|| token.parse::<f32>().ok())
                    .filter(|v| v.is_finite())
                else {
                    continue;
                };
                match key {
                    "VALUES" | "POINTS" => {
                        p.values[i] = value;
                        if note.is_some() {
                            p.mode = ValueMode::Notes;
                        }
                    }
                    "GATES" => p.enabled[i] = value >= 0.5,
                    "PROB" => p.probability[i] = value.clamp(0.0, 1.0),
                    "RATCHETS" => p.ratchets[i] = value.round().clamp(1.0, 8.0) as u8,
                    "GLIDES" => p.glide[i] = value.clamp(0.0, 10.0),
                    _ => {}
                }
            }
            if matches!(key, "VALUES" | "POINTS") && count > 0 {
                p.count = count;
                if matches!(m.kind, Kind::Steps | Kind::PianoRoll) {
                    m.length = count as f32;
                }
            }
        }
    }
    true
}
/// Change one pattern line without regenerating or deleting the user's other text.
pub fn write_pattern(text: &mut String, pattern: &Pattern, key: &str) {
    let values: Vec<String> = (0..pattern.count)
        .map(|i| match key {
            "VALUES" if pattern.mode == ValueMode::Notes && pattern.values[i].fract() == 0.0 => {
                note_name(pattern.values[i])
            }
            "VALUES" | "POINTS" => pattern.values[i].to_string(),
            "GATES" => if pattern.enabled[i] { "1" } else { "0" }.into(),
            "PROB" => format!("{:.3}", pattern.probability[i]),
            "RATCHETS" => pattern.ratchets[i].to_string(),
            "GLIDES" => format!("{:.4}", pattern.glide[i]),
            _ => String::new(),
        })
        .collect();
    crate::parser::set_parameter(text, &[key], &format!("{key} {}", values.join(" ")));
}

#[derive(Clone)]
pub struct Sequencer {
    pub phase: f32,
    pub index: usize,
    started: bool,
    last_clock: bool,
    last_reset: bool,
    last_gate: bool,
    age: u64,
    last_edge: u64,
    have_edge: bool,
    interval_known: bool,
    period: f32,
    sub: usize,
    accepted: bool,
    value: f32,
    from: f32,
    target: f32,
    glide_age: f32,
    rng: u32,
    count: usize,
    remaining: f32,
    pending: f32,
    roll_note: Option<usize>,
    roll_pitch: f32,
    voices: [Option<usize>; VOICES],
    voice_pitches: [f32; VOICES],
    last_output: [f32; OUTPUTS],
}
impl Default for Sequencer {
    fn default() -> Self {
        Self {
            phase: 0.0,
            index: 0,
            started: false,
            last_clock: false,
            last_reset: false,
            last_gate: false,
            age: 0,
            last_edge: 0,
            have_edge: false,
            interval_known: false,
            period: 0.0,
            sub: 0,
            accepted: true,
            value: 0.0,
            from: 0.0,
            target: 0.0,
            glide_age: 0.0,
            rng: 1234567,
            count: 0,
            remaining: 0.0,
            pending: -1.0,
            roll_note: None,
            roll_pitch: 60.0,
            voices: [None; VOICES],
            voice_pitches: [60.0; VOICES],
            last_output: [0.0; OUTPUTS],
        }
    }
}
impl Sequencer {
    pub fn seeded(seed: u32) -> Self {
        Self {
            rng: seed.max(1),
            ..Self::default()
        }
    }
    fn random(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        self.rng as f32 / u32::MAX as f32
    }
    pub fn process(
        &mut self,
        m: &Module,
        rate: f32,
        input: f32,
        external: bool,
        position: bool,
        running: bool,
    ) -> [f32; OUTPUTS] {
        if !running {
            return self.last_output;
        }
        let reset_high = m.reset >= 0.5;
        let reset = reset_high && !self.last_reset;
        self.last_reset = reset_high;
        let clock_high = if matches!(m.kind, Kind::Steps | Kind::PianoRoll) {
            m.clock >= 0.5
        } else {
            input >= 0.5
        };
        let edge = clock_high && !self.last_clock;
        self.last_clock = clock_high;
        self.age = self.age.wrapping_add(1);
        if external && edge {
            if self.have_edge {
                self.period = self.age.wrapping_sub(self.last_edge).max(1) as f32;
                self.interval_known = true;
            }
            self.last_edge = self.age;
            self.have_edge = true;
        }
        if self.period <= 0.0 {
            self.period = rate / m.frequency.abs().max(0.001);
        }
        let mut out = [0.0; OUTPUTS];
        let width = m.width.clamp(0.01, 0.99);
        match m.kind {
            Kind::Steps | Kind::PianoRoll => {
                let len = m.length.round().clamp(1.0, 32.0) as usize;
                let mut enter = !self.started || reset;
                let mut end = false;
                if reset {
                    self.index = 0;
                    self.phase = 0.0;
                } else if position {
                    let ph = m.position.rem_euclid(1.0);
                    // A position just below zero can round up to 1.
                    let index = ((ph * len as f32).floor() as usize).min(len - 1);
                    end = self.started
                        && index < self.index
                        && (ph - (self.index as f32 + self.phase) / len as f32).abs() > 0.5;
                    enter |= index != self.index;
                    self.index = index;
                    self.phase = (ph * len as f32).fract();
                } else if external {
                    if edge {
                        enter = true;
                        self.phase = 0.0;
                        if self.started {
                            let next = self.index as isize + if m.direction < 0.0 { -1 } else { 1 };
                            end = next < 0 || next >= len as isize;
                            self.index = next.rem_euclid(len as isize) as usize;
                        }
                    } else if self.started {
                        self.phase = (self.phase + 1.0 / self.period).min(1.0);
                    }
                } else if self.started {
                    self.period = rate / m.frequency.abs().max(0.001);
                    self.phase += m.frequency.abs().min(rate * 0.45) / rate;
                    if self.phase >= 1.0 {
                        self.phase = self.phase.fract();
                        enter = true;
                        let next = self.index as isize
                            + if m.direction * m.frequency < 0.0 {
                                -1
                            } else {
                                1
                            };
                        end = next < 0 || next >= len as isize;
                        self.index = next.rem_euclid(len as isize) as usize;
                    }
                }
                self.index %= len;
                // An externally clocked sequencer waits for its first edge (or explicit reset).
                if external && !position && !self.started && !edge && !reset {
                    self.last_output = out;
                    return out;
                }
                if enter {
                    self.accepted = m.pattern.enabled[self.index]
                        && (m.pattern.probability[self.index] >= 1.0
                            || self.random() < m.pattern.probability[self.index]);
                    self.from = self.value;
                    self.glide_age = 0.0;
                    if self.accepted {
                        self.target = m.pattern.values[self.index];
                    }
                }
                if self.accepted {
                    self.target = m.pattern.values[self.index];
                }
                let active = self.accepted && m.pattern.enabled[self.index];
                let ratchets = m.pattern.ratchets[self.index].max(1) as f32;
                let sub = (self.phase * ratchets).floor() as usize;
                let trigger = active && self.phase < 1.0 && (enter || sub != self.sub);
                self.sub = sub;
                let gate = active && self.phase < 1.0 && (self.phase * ratchets).fract() < width;
                let glide = m.pattern.glide[self.index];
                self.glide_age += 1.0 / rate;
                self.value = if glide <= 0.0 {
                    self.target
                } else {
                    self.from + (self.target - self.from) * (self.glide_age / glide).min(1.0)
                };
                out[0] = if m.pattern.gate_grid {
                    gate as u8 as f32
                } else if m.pattern.mode == ValueMode::Notes {
                    hz(self.value)
                } else {
                    self.value
                };
                out[Output::Gate as usize] = gate as u8 as f32;
                out[Output::Trigger as usize] = trigger as u8 as f32;
                out[Output::Phase as usize] =
                    (self.index as f32 + self.phase.min(0.999999)) / len as f32;
                out[Output::End as usize] = end as u8 as f32;
                for (row, cells) in m.step_rows.iter().enumerate() {
                    out[Output::Row2 as usize + row] =
                        (cells[self.index] && self.phase < width) as u8 as f32;
                }
                if m.kind == Kind::PianoRoll {
                    let active = m.roll.at(out[Output::Phase as usize] * len as f32);
                    let note = active.map(|(i, _)| i);
                    let trigger =
                        note.is_some() && (note != self.roll_note || end || reset || !self.started);
                    if let Some((_, n)) = active {
                        self.roll_pitch = n.pitch as f32;
                    }
                    out[0] = hz(self.roll_pitch + m.semitones);
                    out[Output::Raw as usize] = self.roll_pitch + m.semitones;
                    out[Output::Gate as usize] = note.is_some() as u8 as f32;
                    out[Output::Trigger as usize] = trigger as u8 as f32;
                    out[Output::Velocity as usize] = active.map(|(_, n)| n.velocity).unwrap_or(0.0);
                    self.roll_note = note;
                    let step = out[Output::Phase as usize] * len as f32;
                    let previous = self.voices;
                    let active = |i: usize| {
                        m.roll.notes.get(i).is_some_and(|n| {
                            step >= n.start as f32 && step < (n.start + n.length) as f32
                        })
                    };
                    // Keep sustained notes on their original output. At a loop/reset,
                    // assign again in document order for a repeatable first chord.
                    for voice in &mut self.voices {
                        if end || reset || voice.is_some_and(|i| !active(i)) {
                            *voice = None;
                        }
                    }
                    for (index, _) in m.roll.notes.iter().enumerate() {
                        if active(index) && !self.voices.contains(&Some(index)) {
                            if let Some(free) = self.voices.iter_mut().find(|v| v.is_none()) {
                                *free = Some(index);
                            } else {
                                break; // Eight simultaneous notes; sustained voices are never stolen.
                            }
                        }
                    }
                    for (voice, ports) in VOICE_OUTPUTS.iter().enumerate() {
                        let note = self.voices[voice];
                        if let Some(n) = note.and_then(|i| m.roll.notes.get(i)) {
                            self.voice_pitches[voice] = n.pitch as f32;
                            out[ports[1] as usize] = 1.0;
                            out[ports[2] as usize] =
                                (previous[voice] != note || end || reset || !self.started) as u8
                                    as f32;
                            out[ports[3] as usize] = n.velocity;
                        }
                        out[ports[0] as usize] = hz(self.voice_pitches[voice] + m.semitones);
                    }
                }
            }
            Kind::Curve => {
                let old = self.phase;
                if reset {
                    self.phase = 0.0;
                } else if position {
                    self.phase = m.position.rem_euclid(1.0);
                }
                let count = m.pattern.count.max(1);
                let x = self.phase * count as f32;
                let i = x.floor() as usize % count;
                self.index = i;
                let value = m.pattern.values[i]
                    + (m.pattern.values[(i + 1) % count] - m.pattern.values[i]) * x.fract();
                out[0] = if m.pattern.mode == ValueMode::Notes {
                    hz(value)
                } else {
                    value
                } * m.amplitude;
                out[Output::Phase as usize] = self.phase;
                if position {
                    out[Output::End as usize] =
                        (self.started && (self.phase - old).abs() > 0.5 && !reset) as u8 as f32;
                } else {
                    let next = self.phase + m.frequency.clamp(-rate * 0.45, rate * 0.45) / rate;
                    out[Output::End as usize] =
                        (!(0.0..1.0).contains(&next) && !reset) as u8 as f32;
                    self.phase = next.rem_euclid(1.0);
                }
            }
            Kind::Clock => {
                if reset {
                    self.phase = 0.0;
                }
                let high = self.phase < width;
                out[0] = if high { m.amplitude } else { 0.0 };
                out[Output::Phase as usize] = self.phase;
                out[Output::Trigger as usize] = (high && !self.last_gate) as u8 as f32;
                self.last_gate = high;
                self.phase = (self.phase + m.frequency.clamp(-rate * 0.45, rate * 0.45) / rate)
                    .rem_euclid(1.0);
            }
            Kind::Divider | Kind::Multiplier | Kind::Swing | Kind::GateLength => {
                if reset {
                    self.count = 0;
                    self.remaining = 0.0;
                    self.pending = -1.0;
                    self.phase = 0.0;
                    self.have_edge = false;
                    self.interval_known = false;
                }
                let tick = if external || m.kind == Kind::GateLength {
                    edge
                } else {
                    let first = !self.started;
                    self.phase += m.frequency.abs().min(rate * 0.45) / rate;
                    let wrap = self.phase >= 1.0;
                    if wrap {
                        self.phase = self.phase.fract();
                    }
                    self.period = rate / m.frequency.abs().max(0.001);
                    first || wrap
                };
                let ratio = m.ratio.round().clamp(1.0, 64.0);
                let mut fire = false;
                let mut duration = if external && !self.interval_known {
                    rate * 0.001
                } else {
                    self.period * width
                };
                if m.kind == Kind::Multiplier {
                    duration /= ratio;
                }
                if m.kind == Kind::Swing {
                    duration *= 1.0 - m.swing.clamp(0.0, 0.95);
                }
                if tick && !reset {
                    match m.kind {
                        Kind::Divider => {
                            fire = self.count.is_multiple_of(ratio as usize);
                            self.count = self.count.wrapping_add(1);
                            duration *= ratio;
                        }
                        Kind::Multiplier => {
                            fire = true;
                            self.count = (ratio as usize).saturating_sub(1);
                            self.pending = if self.count > 0 && (!external || self.interval_known) {
                                self.period / ratio
                            } else {
                                -1.0
                            };
                        }
                        Kind::Swing => {
                            if self.count.is_multiple_of(2) || m.swing <= 0.0 {
                                fire = true;
                            } else {
                                self.pending = self.period * m.swing.clamp(0.0, 0.95);
                            }
                            self.count = self.count.wrapping_add(1);
                        }
                        Kind::GateLength => {
                            fire = true;
                            duration = m.time * rate;
                        }
                        _ => {}
                    }
                }
                if !tick && self.pending >= 0.0 {
                    self.pending -= 1.0;
                    if self.pending <= 0.0 {
                        fire = true;
                        if m.kind == Kind::Multiplier && self.count > 1 {
                            self.count -= 1;
                            self.pending += self.period / ratio;
                        } else {
                            self.pending = -1.0;
                            self.count = if m.kind == Kind::Multiplier {
                                0
                            } else {
                                self.count
                            };
                        }
                    }
                }
                if fire {
                    self.remaining = duration.max(1.0);
                }
                out[0] = (self.remaining > 0.0) as u8 as f32;
                out[Output::Trigger as usize] = fire as u8 as f32;
                out[Output::Phase as usize] = if external {
                    (self.age.wrapping_sub(self.last_edge) as f32 / self.period).min(1.0)
                } else {
                    self.phase
                };
                self.remaining = (self.remaining - 1.0).max(0.0);
            }
            _ => {}
        }
        self.started = true;
        self.last_output = out;
        out
    }
}

pub fn quantize(input: f32, m: &Module) -> f32 {
    let note = match m.pattern.mode {
        ValueMode::Hz => {
            if input > 0.0 {
                69.0 + 12.0 * (input / 440.0).log2()
            } else {
                return 0.0;
            }
        }
        _ => input,
    };
    let root = m.root.round();
    let center = (note - root).round() as i32;
    let mut best = center;
    let mut distance = f32::INFINITY;
    for n in center.saturating_sub(12)..=center.saturating_add(12) {
        if m.pattern.scale[n.rem_euclid(12) as usize] {
            let d = (note - (n as f32 + root)).abs();
            if d < distance {
                best = n;
                distance = d;
            }
        }
    }
    let value = best as f32 + root;
    if m.pattern.mode == ValueMode::Raw {
        value
    } else {
        hz(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse;
    fn sample(s: &mut Sequencer, m: &Module, clock: f32, external: bool) -> [f32; OUTPUTS] {
        let mut m = m.clone();
        m.clock = clock;
        s.process(&m, 1000.0, clock, external, false, true)
    }
    #[test]
    fn additional_rows_share_clock_but_have_independent_gates() {
        let m = parse("STEPS\nGATES 1 0 1 0\nROW 0 1 0 1\nROW 1 1 0 0").unwrap();
        let mut s = Sequencer::default();
        assert_eq!(sample(&mut s, &m, 0., true)[Output::Row2 as usize], 0.);
        for (a, b, c) in [
            (1., 0., 1.),
            (0., 1., 1.),
            (1., 0., 0.),
            (0., 1., 0.),
            (1., 0., 1.),
        ] {
            let out = sample(&mut s, &m, 1., true);
            assert_eq!(
                (
                    out[0],
                    out[Output::Row2 as usize],
                    out[Output::Row3 as usize]
                ),
                (a, b, c)
            );
            sample(&mut s, &m, 0., true);
        }
        assert_eq!(m.outputs().len(), 7);
    }
    #[test]
    fn gate_grid_outputs_pulses_and_silent_empty_steps() {
        let m = parse("STEPS\nGATES 1 0 1 0").unwrap();
        let mut s = Sequencer::default();
        assert_eq!(sample(&mut s, &m, 0.0, true)[0], 0.0);
        for expected in [1.0, 0.0, 1.0, 0.0, 1.0] {
            let out = sample(&mut s, &m, 1.0, true);
            assert_eq!(out[0], expected);
            assert_eq!(out[Output::Gate as usize], expected);
            sample(&mut s, &m, 0.0, true);
        }
    }
    #[test]
    fn note_parsing_and_serialization_preserve_pitch_and_steps() {
        let m=parse("STEPS\nMODE NOTES\nVALUES C3 Eb3 F#3 A3 - C4\nPROB 1 0.5 1 1 0 1\nRATCHETS 1 2 3 4 1 1").unwrap();
        assert_eq!(m.pattern.values[..4], [48.0, 51.0, 54.0, 57.0]);
        assert!(!m.pattern.enabled[4]);
        assert_eq!(m.length, 6.0);
        assert_eq!(m.pattern.ratchets[3], 4);
        assert_eq!(note_number("Bb-1"), Some(10.0));
        assert!((hz(69.0) - 440.0).abs() < 1e-5);
        let mut text = "STEPS\nMODE NOTES\nmy note".to_string();
        write_pattern(&mut text, &m.pattern, "VALUES");
        write_pattern(&mut text, &m.pattern, "GATES");
        let restored = parse(&text).unwrap();
        assert_eq!(restored.pattern.values[..6], m.pattern.values[..6]);
        assert!(!restored.pattern.enabled[4]);
        assert!(text.contains("my note"));
    }
    #[test]
    fn external_clock_waits_and_first_edge_plays_first_step_reset_wins() {
        let mut m = parse("STEPS\nVALUES 10 20 30").unwrap();
        let mut s = Sequencer::default();
        for _ in 0..10 {
            assert_eq!(sample(&mut s, &m, 0.0, true)[0], 0.0);
        }
        assert_eq!(sample(&mut s, &m, 1.0, true)[0], 10.0);
        assert_eq!(sample(&mut s, &m, 1.0, true)[Output::Trigger as usize], 0.0);
        sample(&mut s, &m, 0.0, true);
        assert_eq!(sample(&mut s, &m, 1.0, true)[0], 20.0);
        sample(&mut s, &m, 0.0, true);
        m.reset = 1.0;
        assert_eq!(sample(&mut s, &m, 1.0, true)[0], 10.0);
        m.reset = 0.0;
        m.direction = -1.0;
        sample(&mut s, &m, 0.0, true);
        let out = sample(&mut s, &m, 1.0, true);
        assert_eq!(out[0], 30.0);
        assert_eq!(out[Output::End as usize], 1.0);
    }
    #[test]
    fn position_overrides_clock_and_curve_interpolates_wraps_and_reverses() {
        let mut m = parse("STEPS\nVALUES 1 2 3 4").unwrap();
        m.position = 0.625;
        m.clock = 1.0;
        let mut s = Sequencer::default();
        assert_eq!(s.process(&m, 1000.0, 0.0, true, true, true)[0], 3.0);
        let mut m = parse("CURVE\nPOINTS 0 1 0 -1").unwrap();
        let mut s = Sequencer::default();
        for (pos, want) in [(0.125, 0.5), (0.75, -1.0), (1.125, 0.5), (-0.25, -1.0)] {
            m.position = pos;
            assert!((s.process(&m, 1000.0, 0.0, false, true, true)[0] - want).abs() < 1e-6);
        }
        let m = parse("CURVE\nMODE NOTES\nPOINTS 69 69").unwrap();
        assert_eq!(
            Sequencer::default().process(&m, 1000.0, 0.0, false, false, true)[0],
            440.0
        );
    }
    #[test]
    fn pauses_hold_time_and_probability_rests_glide_ratchets_work() {
        let m = parse("STEPS\nFREQ 10\nVALUES 1 0\nPROB 1 0\nRATCHETS 4 1\nGLIDES 0.05 0").unwrap();
        let mut s = Sequencer::default();
        let first = sample(&mut s, &m, 0.0, false);
        assert!(first[0] > 0.0 && first[0] < 0.03);
        for _ in 0..500 {
            assert_eq!(s.process(&m, 1000.0, 0.0, false, false, false), first);
        }
        let mut triggers = 1;
        for _ in 1..100 {
            triggers += sample(&mut s, &m, 0.0, false)[Output::Trigger as usize] as usize;
        }
        assert_eq!(triggers, 4);
        for _ in 0..110 {
            let out = sample(&mut s, &m, 0.0, false);
            if s.index == 1 {
                assert_eq!(out[Output::Gate as usize], 0.0);
            }
        }
    }
    #[test]
    fn clock_utilities_have_exact_edges_and_multiplier_one_is_unity() {
        for (text, expected) in [
            ("DIVIDER\nRATIO 2", vec![0, 200, 400]),
            (
                "MULTIPLIER\nRATIO 2",
                vec![0, 100, 150, 200, 250, 300, 350, 400, 450],
            ),
            ("MULTIPLIER\nRATIO 1", vec![0, 100, 200, 300, 400]),
            ("SWING\nSWING 0.25", vec![0, 125, 200, 325, 400]),
            ("SWING\nSWING 0", vec![0, 100, 200, 300, 400]),
        ] {
            let m = parse(text).unwrap();
            let mut s = Sequencer::default();
            let mut got = vec![];
            for i in 0..500 {
                let out = sample(&mut s, &m, if i % 100 == 0 { 1.0 } else { 0.0 }, true);
                if out[Output::Trigger as usize] > 0.0 {
                    got.push(i);
                }
            }
            assert_eq!(got, expected, "{text}");
        }
    }
    #[test]
    fn gate_length_is_measured_in_samples_and_retriggers() {
        let m = parse("GATELENGTH\nTIME 10 ms").unwrap();
        let mut s = Sequencer::default();
        for i in 0..30 {
            let out = sample(&mut s, &m, if i == 0 || i == 5 { 1.0 } else { 0.0 }, true);
            assert_eq!(out[0], if i < 15 { 1.0 } else { 0.0 }, "sample {i}");
        }
    }
    #[test]
    fn quantizer_units_and_scale_are_explicit() {
        let m = parse("QUANTIZER\nMODE RAW\nSCALE MAJOR").unwrap();
        assert_eq!(quantize(61.1, &m), 62.0);
        let m = parse("QUANTIZER\nMODE NOTES\nSCALE MINOR").unwrap();
        assert!((quantize(63.1, &m) - hz(63.0)).abs() < 1e-4);
        let m = parse("QUANTIZER\nMODE HZ\nSCALE CHROMATIC").unwrap();
        assert!((quantize(442.0, &m) - 440.0).abs() < 1e-4);
        assert_eq!(quantize(0.0, &m), 0.0);
    }
}

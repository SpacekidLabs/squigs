//! Piano-roll documents are immutable during playback; editing serializes note lines.
use std::sync::Arc;
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub start: usize,
    pub length: usize,
    pub pitch: u8,
    pub velocity: f32,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Roll {
    pub notes: Vec<Note>,
}
impl Default for Roll {
    fn default() -> Self {
        Self {
            notes: [60, 64, 67, 69]
                .into_iter()
                .enumerate()
                .map(|(i, pitch)| Note {
                    start: i * 4,
                    length: 3,
                    pitch,
                    velocity: 0.8,
                })
                .collect(),
        }
    }
}
impl Roll {
    // The legacy main output retains latest-starting-note priority.
    pub fn at(&self, step: f32) -> Option<(usize, &Note)> {
        self.notes
            .iter()
            .enumerate()
            .filter(|(_, n)| step >= n.start as f32 && step < (n.start + n.length) as f32)
            .max_by_key(|(_, n)| n.start)
    }
    pub fn write(&self, text: &mut String) {
        let mut lines: Vec<String> = text
            .lines()
            .filter(|s| {
                !matches!(
                    s.split_whitespace()
                        .next()
                        .unwrap_or("")
                        .to_uppercase()
                        .as_str(),
                    "NOTES" | "NOTE"
                )
            })
            .map(str::to_owned)
            .collect();
        lines.push("NOTES".into());
        for n in &self.notes {
            lines.push(format!(
                "NOTE {} {} {} {:.4}",
                n.start,
                n.length,
                crate::sequence::note_name(n.pitch as f32),
                n.velocity
            ));
        }
        *text = lines.join("\n");
    }
}
pub fn parse_line(line: &str, roll: &mut Arc<Roll>, started: &mut bool) -> bool {
    let parts: Vec<_> = line.split_whitespace().collect();
    if !matches!(parts.first().copied(), Some("NOTE" | "NOTES")) {
        return false;
    }
    let roll = Arc::make_mut(roll);
    if !*started {
        roll.notes.clear();
        *started = true;
    }
    if parts.len() == 5 && roll.notes.len() < 128 {
        if let (Ok(start), Ok(length), Some(pitch), Ok(velocity)) = (
            parts[1].parse::<usize>(),
            parts[2].parse::<usize>(),
            crate::sequence::note_number(parts[3]).or_else(|| parts[3].parse::<f32>().ok()),
            parts[4].parse::<f32>(),
        ) {
            if start < 32 && length > 0 && pitch.is_finite() && velocity.is_finite() {
                roll.notes.push(Note {
                    start,
                    length: length.min(32 - start),
                    pitch: pitch.round().clamp(0., 127.) as u8,
                    velocity: velocity.clamp(0., 1.),
                });
            }
        }
    }
    true
}
/// Constant-power pan; exact endpoints avoid a faint signal in the silent channel.
pub fn pan(input: f32, position: f32) -> [f32; 2] {
    let p = position.clamp(-1., 1.);
    if p <= -1. {
        [input, 0.]
    } else if p >= 1. {
        [0., input]
    } else {
        let angle = (p + 1.) * std::f32::consts::FRAC_PI_4;
        [input * angle.cos(), input * angle.sin()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        parser::{parse, Output},
        sequence::Sequencer,
    };
    #[test]
    fn roll_roundtrips_lengths_velocities_rests_and_empty_pattern() {
        let mut text = "PIANO ROLL\nNOTES\nNOTE 0 3 C4 0.25\nNOTE 6 2 F#4 0.9".to_string();
        let m = parse(&text).unwrap();
        assert_eq!(m.roll.notes.len(), 2);
        assert!(m.roll.at(4.0).is_none());
        assert_eq!(m.roll.at(6.0).unwrap().1.pitch, 66);
        m.roll.write(&mut text);
        assert_eq!(parse(&text).unwrap().roll, m.roll);
        Roll { notes: vec![] }.write(&mut text);
        assert!(parse(&text).unwrap().roll.notes.is_empty());
        assert!(
            parse("PIANO ROLL\nNOTE 90 3 C4 1\nNOTE 0 0 C4 1\nNOTE 0 1 NaN 1")
                .unwrap()
                .roll
                .notes
                .is_empty()
        );
    }
    #[test]
    fn roll_has_note_lengths_rests_retriggers_velocity_and_clock_wait() {
        let mut m = parse("PIANO ROLL\nLENGTH 4\nRATE 1\nNOTES\nNOTE 0 2 A4 0.25\nNOTE 3 1 C5 0.9")
            .unwrap();
        let mut seq = Sequencer::default();
        let out = seq.process(&m, 100., 0., true, false, true);
        assert_eq!(out[Output::Gate as usize], 0.);
        m.clock = 1.;
        let out = seq.process(&m, 100., 0., true, false, true);
        assert_eq!(out[0], 440.);
        assert_eq!(out[Output::Trigger as usize], 1.);
        assert_eq!(out[Output::Velocity as usize], 0.25);
        m.clock = 0.;
        seq.process(&m, 100., 0., true, false, true);
        m.clock = 1.;
        let out = seq.process(&m, 100., 0., true, false, true);
        assert_eq!(out[Output::Trigger as usize], 0.);
        assert_eq!(out[Output::Gate as usize], 1.);
        m.clock = 0.;
        seq.process(&m, 100., 0., true, false, true);
        m.clock = 1.;
        let out = seq.process(&m, 100., 0., true, false, true);
        assert_eq!(out[Output::Gate as usize], 0.);
        assert_eq!(out[0], 440.);
        m.clock = 0.;
        seq.process(&m, 100., 0., true, false, true);
        m.clock = 1.;
        let out = seq.process(&m, 100., 0., true, false, true);
        assert_eq!(out[Output::Trigger as usize], 1.);
        assert_eq!(out[Output::Velocity as usize], 0.9);
        m.reset = 1.;
        let out = seq.process(&m, 100., 0., true, false, true);
        assert_eq!(out[0], 440.);
        assert_eq!(out[Output::Trigger as usize], 1.);
        let paused = seq.process(&m, 100., 0., true, false, false);
        assert_eq!(paused[Output::Phase as usize], out[Output::Phase as usize]);
    }
    #[test]
    fn polyphony_keeps_sustained_voices_and_transposes_every_pitch() {
        use crate::parser::VOICE_OUTPUTS;
        let mut m =
            parse("PIANO ROLL\nLENGTH 8\nNOTES\nNOTE 0 2 C4 0.2\nNOTE 0 6 E4 0.4\nNOTE 2 2 G4 0.8")
                .unwrap();
        let mut seq = Sequencer::default();
        let first = seq.process(&m, 100., 0., false, true, true);
        for (i, midi) in [60., 64.].into_iter().enumerate() {
            assert_eq!(
                first[VOICE_OUTPUTS[i][0] as usize],
                crate::sequence::hz(midi)
            );
            assert_eq!(first[VOICE_OUTPUTS[i][1] as usize], 1.);
            assert_eq!(first[VOICE_OUTPUTS[i][2] as usize], 1.);
        }
        m.position = 2. / 8.;
        let next = seq.process(&m, 100., 0., false, true, true);
        assert_eq!(next[VOICE_OUTPUTS[0][0] as usize], crate::sequence::hz(67.));
        assert_eq!(next[VOICE_OUTPUTS[0][2] as usize], 1.);
        assert_eq!(next[VOICE_OUTPUTS[1][0] as usize], crate::sequence::hz(64.));
        assert_eq!(
            next[VOICE_OUTPUTS[1][2] as usize], 0.,
            "Sustained voice is not retriggered"
        );
        m.semitones = 12.;
        let shifted = seq.process(&m, 100., 0., false, true, true);
        assert_eq!(shifted[0], crate::sequence::hz(79.));
        assert_eq!(shifted[Output::Raw as usize], 79.);
        assert_eq!(
            shifted[VOICE_OUTPUTS[0][0] as usize],
            crate::sequence::hz(79.)
        );
        assert_eq!(
            shifted[VOICE_OUTPUTS[1][0] as usize],
            crate::sequence::hz(76.)
        );
        assert_eq!(shifted[VOICE_OUTPUTS[0][3] as usize], 0.8);
        m.position = 7. / 8.;
        let rest = seq.process(&m, 100., 0., false, true, true);
        for ports in VOICE_OUTPUTS {
            assert_eq!(rest[ports[1] as usize], 0.);
            assert_eq!(rest[ports[3] as usize], 0.);
        }
        m.position = 0.;
        let looped = seq.process(&m, 100., 0., false, true, true);
        assert_eq!(looped[VOICE_OUTPUTS[0][2] as usize], 1.);
        assert_eq!(
            looped[VOICE_OUTPUTS[1][0] as usize],
            crate::sequence::hz(76.)
        );
    }
    #[test]
    fn eight_voice_chord_waits_for_clock_and_reset_retriggers_all_voices() {
        use crate::parser::VOICE_OUTPUTS;
        let mut text = "PIANO ROLL\nNOTES".to_owned();
        for i in 0..10 {
            text.push_str(&format!("\nNOTE 0 4 {} 0.5", 60 + i));
        }
        let mut m = parse(&text).unwrap();
        let mut seq = Sequencer::default();
        let waiting = seq.process(&m, 100., 0., true, false, true);
        for ports in VOICE_OUTPUTS {
            assert_eq!(waiting[ports[1] as usize], 0.);
        }
        m.clock = 1.;
        let chord = seq.process(&m, 100., 0., true, false, true);
        for (i, ports) in VOICE_OUTPUTS.iter().enumerate() {
            assert_eq!(
                chord[ports[0] as usize],
                crate::sequence::hz(60. + i as f32)
            );
            assert_eq!(chord[ports[1] as usize], 1.);
        }
        m.reset = 1.;
        let reset = seq.process(&m, 100., 0., true, false, true);
        for ports in VOICE_OUTPUTS {
            assert_eq!(reset[ports[2] as usize], 1.);
        }
        let saved = serde_json::to_string(&VOICE_OUTPUTS).unwrap();
        let restored: [[Output; 4]; 8] = serde_json::from_str(&saved).unwrap();
        assert_eq!(restored, VOICE_OUTPUTS);
    }
    #[test]
    fn panning_preserves_power_and_exact_endpoints() {
        assert_eq!(pan(1., -1.), [1., 0.]);
        assert_eq!(pan(1., 1.), [0., 1.]);
        for i in 0..=200 {
            let [l, r] = pan(1., i as f32 / 100. - 1.);
            assert!((l * l + r * r - 1.).abs() < 1e-6);
        }
    }
}

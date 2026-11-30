//! MIDI input without a device: messages in, held notes and controller moves out.
//! The MIDI thread writes notes straight to the KEYBOARD monitors, so playing doesn't
//! wait for the next picture on screen. Nothing here runs on the audio thread.
use crate::audio::Monitor;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Which knob moves a control.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Knob {
    /// 0–15
    pub channel: u8,
    /// 0–127
    pub controller: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Message {
    On { note: u8, velocity: f32 },
    Off { note: u8 },
    AllOff,
    Move { knob: Knob, value: f32 },
}
impl Message {
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let status = *bytes.first()?;
        let a = *bytes.get(1)? & 127;
        let b = *bytes.get(2)? & 127;
        match status & 0xf0 {
            0x90 if b > 0 => Some(Self::On {
                note: a,
                velocity: b as f32 / 127.0,
            }),
            0x80 | 0x90 => Some(Self::Off { note: a }),
            // All sound off, all notes off and the mode changes that imply it.
            0xb0 if a == 120 || a >= 123 => Some(Self::AllOff),
            0xb0 => Some(Self::Move {
                knob: Knob {
                    channel: status & 15,
                    controller: a,
                },
                value: b as f32 / 127.0,
            }),
            _ => None,
        }
    }
}

struct Held {
    port: String,
    note: u8,
    velocity: f32,
}

/// Notes held on every connected device, and the keyboards they play.
#[derive(Default)]
pub struct Notes {
    held: Vec<Held>,
    keyboards: Vec<Arc<Monitor>>,
    /// Keyboards played with the mouse or the computer keyboard right now.
    local: Vec<bool>,
    /// Notes held on them there, for poly voices.
    chords: Vec<Vec<(u8, f32)>>,
}
impl Notes {
    /// The latest note still held.
    pub fn current(&self) -> Option<(u8, f32)> {
        self.held.last().map(|h| (h.note, h.velocity))
    }
    /// Returns a controller move, which the caller handles.
    pub fn receive(&mut self, port: &str, message: Message) -> Option<(Knob, f32)> {
        match message {
            Message::On { note, velocity } => {
                self.held.retain(|h| h.port != port || h.note != note);
                self.held.push(Held {
                    port: port.into(),
                    note,
                    velocity,
                });
            }
            Message::Off { note } => self.held.retain(|h| h.port != port || h.note != note),
            Message::AllOff => self.held.retain(|h| h.port != port),
            Message::Move { knob, value } => return Some((knob, value)),
        }
        self.play();
        None
    }
    /// A device is gone, and so are its notes.
    pub fn unplugged(&mut self, port: &str) {
        self.held.retain(|h| h.port != port);
        self.play();
    }
    /// Called each frame with every keyboard and what is played on it locally.
    pub fn perform(&mut self, keyboards: Vec<(Arc<Monitor>, Vec<u8>, f32)>) {
        self.local = keyboards.iter().map(|k| !k.1.is_empty()).collect();
        self.chords = keyboards
            .iter()
            .map(|(_, notes, velocity)| notes.iter().map(|n| (*n, *velocity)).collect())
            .collect();
        for (monitor, notes, velocity) in &keyboards {
            if let Some(note) = notes.last() {
                monitor.play_note(Some(*note), *velocity);
            }
        }
        self.keyboards = keyboards.into_iter().map(|k| k.0).collect();
        self.play();
    }
    fn play(&self) {
        let (note, velocity) = self.current().unzip();
        for (monitor, chord) in self.keyboards.iter().zip(&self.chords) {
            let midi = self.held.iter().map(|h| (h.note, h.velocity));
            monitor.hold(midi.chain(chord.iter().copied()));
        }
        for (monitor, local) in self.keyboards.iter().zip(&self.local) {
            if !local {
                monitor.play_note(note, velocity.unwrap_or(0.0));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        audio::Engine,
        graph::Graph,
        model::{Drawing, Project, INK},
        parser::Output,
    };

    fn on(note: u8, velocity: u8) -> Message {
        Message::parse(&[0x90, note, velocity]).unwrap()
    }

    #[test]
    fn messages_are_understood_and_others_ignored() {
        assert_eq!(
            Message::parse(&[0x93, 60, 127]),
            Some(Message::On {
                note: 60,
                velocity: 1.0
            })
        );
        assert_eq!(
            Message::parse(&[0x90, 60, 0]),
            Some(Message::Off { note: 60 })
        );
        assert_eq!(
            Message::parse(&[0x81, 60, 40]),
            Some(Message::Off { note: 60 })
        );
        assert_eq!(Message::parse(&[0xb0, 123, 0]), Some(Message::AllOff));
        let knob = Knob {
            channel: 2,
            controller: 74,
        };
        assert_eq!(
            Message::parse(&[0xb2, 74, 127]),
            Some(Message::Move { knob, value: 1.0 })
        );
        for other in [&[][..], &[0x90], &[0xf8], &[0xe0, 0, 64], &[0xfe, 1, 2]] {
            assert_eq!(Message::parse(other), None);
        }
    }

    #[test]
    fn a_midi_keyboard_plays_keyboard_with_velocity_and_last_note_priority() {
        let mut p = Project::empty();
        let id = p.add(
            Drawing::Rectangle {
                position: [0.0; 2],
                size: [100.0; 2],
                text: "KEYBOARD".into(),
            },
            INK,
        );
        let mut engine = Engine::new(&Graph::from_project(&p), 48_000.0);
        let monitor = engine.monitor(id).unwrap();
        let mut notes = Notes::default();
        notes.perform(vec![(monitor.clone(), vec![], 1.0)]);
        let state = |engine: &mut Engine| {
            engine.sample(true, false);
            (
                engine.value(id).unwrap().round(),
                engine.output(id, Output::Gate).unwrap(),
                engine.output(id, Output::Velocity).unwrap(),
            )
        };
        notes.receive("a", on(69, 64));
        let (hz, gate, velocity) = state(&mut engine);
        assert_eq!((hz, gate), (440.0, 1.0));
        assert!((velocity - 64.0 / 127.0).abs() < 0.01);
        notes.receive("b", on(81, 127));
        assert_eq!(state(&mut engine), (880.0, 1.0, 1.0));
        notes.receive("b", Message::Off { note: 81 });
        assert_eq!(state(&mut engine).0, 440.0, "back to the note still held");
        // A redraw without local playing must not release it.
        notes.perform(vec![(monitor.clone(), vec![], 1.0)]);
        assert_eq!(state(&mut engine).1, 1.0);
        // The mouse takes over while it is down.
        notes.perform(vec![(monitor.clone(), vec![57], 1.0)]);
        assert_eq!(state(&mut engine).0, 220.0);
        notes.perform(vec![(monitor, vec![], 1.0)]);
        assert_eq!(state(&mut engine).0, 440.0);
        // Unplugging releases what that device held, and only that.
        notes.receive("b", on(81, 127));
        notes.unplugged("a");
        assert_eq!(state(&mut engine), (880.0, 1.0, 1.0));
        notes.unplugged("b");
        assert_eq!(state(&mut engine).1, 0.0);
    }
}

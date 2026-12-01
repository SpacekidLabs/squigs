//! MIDI devices, and knobs assigned to controls.
use super::{Editor, MUTED};
use crossbeam_queue::ArrayQueue;
use eframe::egui;
use midir::{MidiInput, MidiInputConnection};
use squigs::{
    midi::{Knob, Message, Notes},
    model::{Element, Id},
    parser::{Kind, Param},
};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

const SCAN: Duration = Duration::from_secs(2);

#[derive(Clone)]
pub(super) struct Shared {
    pub notes: Arc<Mutex<Notes>>,
    pub moves: Arc<ArrayQueue<(Knob, f32)>>,
}
impl Default for Shared {
    fn default() -> Self {
        Self {
            notes: Default::default(),
            moves: Arc::new(ArrayQueue::new(1024)),
        }
    }
}
impl Shared {
    pub fn receive(&self, port: &str, bytes: &[u8]) {
        if let Some(message) = Message::parse(bytes) {
            let moved = self.notes.lock().unwrap().receive(port, message);
            if let Some(moved) = moved {
                self.moves.force_push(moved);
            }
        }
    }
}

/// Open devices. Scanned from the window's thread: macOS updates its list there.
#[derive(Default)]
pub(super) struct Devices {
    open: Vec<(String, MidiInputConnection<()>)>,
    next: Option<Instant>,
    pub error: Option<String>,
}
impl Devices {
    fn scan(&mut self, shared: &Shared, ctx: &egui::Context) -> Result<(), String> {
        let input = MidiInput::new("Squigs").map_err(|e| e.to_string())?;
        let ports: Vec<_> = input
            .ports()
            .into_iter()
            .filter_map(|port| Some((input.port_name(&port).ok()?, port)))
            .collect();
        let names: Vec<_> = ports.iter().map(|p| p.0.as_str()).collect();
        self.open.retain(|(name, _)| {
            let present = names.contains(&name.as_str());
            if !present {
                shared.notes.lock().unwrap().unplugged(name);
            }
            present
        });
        for (name, port) in &ports {
            if self.open.iter().any(|(open, _)| open == name) {
                continue;
            }
            let input = MidiInput::new("Squigs").map_err(|e| e.to_string())?;
            let (shared, ctx, source) = (shared.clone(), ctx.clone(), name.clone());
            let connection = input.connect(
                port,
                "squigs",
                move |_, bytes, ()| {
                    shared.receive(&source, bytes);
                    ctx.request_repaint();
                },
                (),
            );
            match connection {
                Ok(connection) => self.open.push((name.clone(), connection)),
                Err(e) => self.error = Some(format!("{name}: {e}")),
            }
        }
        Ok(())
    }
}

pub(super) fn is_control(e: &Element) -> bool {
    e.module().is_some_and(|m| m.kind == Kind::Dc)
}

impl Editor {
    pub(super) fn start_midi(&mut self) {
        self.midi_devices = Some(Devices::default());
    }
    pub(super) fn poll_midi(&mut self, ctx: &egui::Context) {
        if let Some(devices) = &mut self.midi_devices {
            let now = Instant::now();
            if devices.next.is_none_or(|next| now >= next) {
                devices.next = Some(now + SCAN);
                devices.error = None;
                if let Err(e) = devices.scan(&self.midi, ctx) {
                    devices.error = Some(e);
                }
            }
            ctx.request_repaint_after(SCAN);
        }
        self.apply_knobs(Instant::now());
    }
    fn apply_knobs(&mut self, now: Instant) {
        // Only where each knob ended up since the last frame.
        let mut moves: Vec<(Knob, f32)> = vec![];
        while let Some((knob, value)) = self.midi.moves.pop() {
            moves.retain(|(k, _)| *k != knob);
            moves.push((knob, value));
        }
        if moves.is_empty() {
            return;
        }
        let before = self.project.clone();
        if let Some(e) = self
            .midi_learn
            .and_then(|id| self.project.element_mut(id))
            .filter(|e| is_control(e))
        {
            e.midi = moves.last().map(|m| m.0);
            self.midi_learn = None;
        }
        for (knob, value) in moves {
            for e in &mut self.project.elements {
                if e.midi == Some(knob) && is_control(e) {
                    if let Some(text) = e.text_mut() {
                        Param::Value.write(text, value);
                    }
                }
            }
        }
        if self.project != before {
            // One undo step per turn, not per message.
            if self
                .knob_moved
                .is_none_or(|last| now.duration_since(last) > Duration::from_secs(1))
            {
                self.history.record(before, &self.project);
            }
            self.knob_moved = Some(now);
        }
    }
    /// The assignment of one control, in the inspector.
    pub(super) fn midi_control_ui(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(e) = self.project.element_mut(id).filter(|e| is_control(e)) else {
            return;
        };
        ui.separator();
        ui.horizontal(|ui| {
            if self.midi_learn == Some(id) {
                ui.label("Turn a knob on your MIDI device…");
                if ui.button("Cancel").clicked() {
                    self.midi_learn = None;
                }
            } else if let Some(knob) = e.midi {
                ui.label(format!(
                    "MIDI knob {} · channel {}",
                    knob.controller,
                    knob.channel + 1
                ));
                if ui.button("Clear").clicked() {
                    e.midi = None;
                }
            } else if ui.button("Assign a MIDI knob").clicked() {
                self.midi_learn = Some(id);
            }
        });
    }
    pub(super) fn midi_settings_ui(&mut self, ui: &mut egui::Ui) {
        let Some(devices) = &self.midi_devices else {
            return;
        };
        ui.add_space(16.0);
        super::heading(ui, "MIDI");
        super::inset(ui, |ui| {
            if devices.open.is_empty() {
                ui.label("No MIDI device connected");
            }
            for (name, _) in &devices.open {
                ui.label(name);
            }
            if let Some(error) = &devices.error {
                ui.label(egui::RichText::new(error).size(11.0).color(MUTED));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use squigs::{
        model::{Drawing, Project, INK},
        project,
    };

    #[test]
    fn a_knob_is_learned_moves_its_control_and_is_remembered() {
        let mut e = Editor::create(egui::Context::default());
        e.project = Project::empty();
        let add = |e: &mut Editor, text: &str| {
            e.project.add(
                Drawing::Rectangle {
                    position: [0.0; 2],
                    size: [100.0; 2],
                    text: text.into(),
                },
                INK,
            )
        };
        let knob = add(&mut e, "KNOB\nVALUE 0.2");
        let other = add(&mut e, "FADER\nVALUE 0.3");
        let old = e.project.clone();
        let value = |e: &Editor, id| e.project.element(id).unwrap().module().unwrap().value;
        let start = Instant::now();
        // Unassigned knobs do nothing.
        e.midi.receive("device", &[0xb0, 21, 127]);
        e.apply_knobs(start);
        assert_eq!(e.project, old);

        e.midi_learn = Some(knob);
        e.midi.receive("device", &[0xb0, 21, 0]);
        e.apply_knobs(start);
        assert_eq!(e.midi_learn, None);
        let learned = e.project.clone();
        for i in 0..100u8 {
            e.midi.receive("device", &[0xb0, 21, i]);
            e.midi.receive("device", &[0xb1, 21, 127]);
            e.apply_knobs(start + Duration::from_millis(1500 + i as u64));
        }
        assert!((value(&e, knob) - 99.0 / 127.0).abs() < 0.001);
        assert_eq!(value(&e, other), 0.3);
        let turned = e.project.clone();
        e.undo();
        assert_eq!(e.project, learned, "a turn is one undo step");
        e.redo();
        assert_eq!(e.project, turned);

        let text = serde_json::to_string(&turned).unwrap();
        assert_eq!(project::decode(&text).unwrap(), turned);
        assert!(!serde_json::to_string(&old).unwrap().contains("midi"));
        // Enough unread messages don't block the MIDI thread.
        for i in 0..5000u32 {
            e.midi.receive("device", &[0xb0, 21, (i % 128) as u8]);
        }
        e.apply_knobs(start + Duration::from_secs(9));
        assert!((value(&e, knob) - 7.0 / 127.0).abs() < 0.001);
    }
}

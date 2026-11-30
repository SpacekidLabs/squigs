//! Cables that show what passes through them.
use super::{color, Editor, MINT};
use eframe::egui::{self, Pos2, Stroke};
use squigs::{model::Id, parser::Output};
use std::collections::HashMap;

/// How long a pulse takes along a cable, in seconds.
const TRAVEL: f64 = 0.28;

#[derive(Clone, Copy, Default)]
pub(super) struct Signal {
    level: f32,
    /// When the last sudden rise began.
    pulse: Option<f64>,
}
impl Signal {
    pub fn update(&mut self, peak: f32, now: f64, elapsed: f32) {
        let before = self.level;
        self.level = peak.max(before * (-elapsed / 0.12).exp());
        if peak >= 0.1 && before < peak * 0.6 {
            self.pulse = Some(now);
        }
    }
    /// 0 for silence (below −60 dB), 1 from full level.
    pub fn brightness(&self) -> f32 {
        if self.level <= 0.001 {
            0.0
        } else {
            (1.0 + self.level.log10() / 3.0).clamp(0.0, 1.0)
        }
    }
    /// Place of the moving pulse along the cable.
    pub fn pulse(&self, now: f64) -> Option<f32> {
        let at = (now - self.pulse?) / TRAVEL;
        (0.0..1.0).contains(&at).then_some(at as f32)
    }
}

#[derive(Default)]
pub(super) struct Signals {
    by_output: HashMap<(Id, Output), Signal>,
    time: f64,
}

impl Editor {
    /// Reads the peaks once per frame while playing.
    pub(super) fn poll_signals(&mut self, ctx: &egui::Context) {
        let show = self.settings.show_signals;
        let Some(audio) = &self.audio else {
            return;
        };
        audio.watch(show);
        if !show || !self.playing {
            self.signals.by_output.clear();
            return;
        }
        let now = ctx.input(|i| i.time);
        let elapsed = (now - self.signals.time).clamp(0.0, 0.5) as f32;
        self.signals.time = now;
        let mut next = HashMap::new();
        for edge in &self.graph.edges {
            let key = (self.graph.nodes[edge.from].id, edge.output);
            if next.contains_key(&key) {
                continue;
            }
            let Some(monitor) = audio.monitor(key.0) else {
                continue;
            };
            let mut signal = self.signals.by_output.remove(&key).unwrap_or_default();
            signal.update(monitor.take_peak(key.1), now, elapsed);
            next.insert(key, signal);
        }
        self.signals.by_output = next;
    }
    /// The glow under a cable, and the pulse on top of it.
    pub(super) fn paint_signal(
        &self,
        p: &egui::Painter,
        from: Option<(Id, Output)>,
        points: &[Pos2],
    ) {
        let Some(signal) = from.and_then(|key| self.signals.by_output.get(&key)) else {
            return;
        };
        let bright = signal.brightness();
        if bright > 0.0 {
            p.add(egui::Shape::line(
                points.to_vec(),
                Stroke::new(
                    (2.0 + 6.0 * bright) * self.zoom.sqrt(),
                    color(MINT).gamma_multiply(0.08 + 0.3 * bright),
                ),
            ));
        }
        if let Some(at) = signal.pulse(self.signals.time) {
            let i = ((points.len() - 1) as f32 * at) as usize;
            p.circle_filled(points[i], 4.0 * self.zoom.sqrt(), color(MINT));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_sound_and_triggers_look_different() {
        let mut silent = Signal::default();
        let mut sound = Signal::default();
        for i in 0..30 {
            silent.update(0.0, i as f64 * 0.03, 0.03);
            sound.update(0.3, i as f64 * 0.03, 0.03);
        }
        assert_eq!(silent.brightness(), 0.0);
        assert!(sound.brightness() > 0.7);
        assert!(silent.pulse(0.9).is_none() && sound.pulse(0.9).is_none());
        // A trigger seen in one frame: a pulse on its way and a glow that fades.
        let mut trigger = Signal::default();
        for i in 0..20 {
            trigger.update(if i % 10 == 5 { 1.0 } else { 0.0 }, i as f64 * 0.03, 0.03);
            if i == 7 || i == 17 {
                assert!(trigger.pulse(i as f64 * 0.03).is_some());
                assert!(trigger.brightness() > 0.5);
            }
        }
        for i in 20..80 {
            trigger.update(0.0, i as f64 * 0.03, 0.03);
        }
        assert_eq!(trigger.brightness(), 0.0);
        // A held gate pulses once and stays lit.
        let mut gate = Signal::default();
        for i in 0..60 {
            gate.update(1.0, i as f64 * 0.03, 0.03);
        }
        assert!(gate.pulse(1.8).is_none() && gate.brightness() == 1.0);
    }
}

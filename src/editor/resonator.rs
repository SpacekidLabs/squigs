use super::*;
use squigs::resonator::{frequency, write_modes, Mode};

pub(super) fn settings(ui: &mut egui::Ui, text: &mut String, m: &parser::Module) {
    ui.label("Drag peaks to tune and balance; Shift-drag to change their decay. An input excites the bank. Material stretches tuning; Brightness reduces upper-mode levels.");
    let mut modes = m.modes;
    let mut changed = false;
    egui::Grid::new("resonator-modes").show(ui, |ui| {
        for heading in ["Mode", "Ratio", "Level", "Decay ×"] {
            ui.label(heading);
        }
        ui.end_row();
        for (i, mode) in modes.iter_mut().enumerate() {
            ui.label((i + 1).to_string());
            changed |= ui
                .add(
                    egui::DragValue::new(&mut mode.ratio)
                        .speed(0.01)
                        .range(0.25..=16.0),
                )
                .changed();
            changed |= ui
                .add(
                    egui::DragValue::new(&mut mode.level)
                        .speed(0.01)
                        .range(0.0..=1.0),
                )
                .changed();
            changed |= ui
                .add(
                    egui::DragValue::new(&mut mode.decay)
                        .speed(0.01)
                        .range(0.1..=4.0),
                )
                .changed();
            ui.end_row();
        }
    });
    if ui.button("Restore harmonic profile").clicked() {
        modes = squigs::resonator::default_modes();
        changed = true;
    }
    if changed {
        write_modes(text, &modes);
    }
}

impl Editor {
    pub(super) fn resonator_rect(&self, id: Id) -> Option<Rect> {
        let e = self.project.element(id)?;
        if e.module()?.kind != Kind::Modal {
            return None;
        }
        let bounds = self.bounds(e)?;
        let r = Rect::from_min_max(
            bounds.min + Vec2::new(18.0, 64.0) * self.zoom,
            bounds.max - Vec2::new(58.0, 58.0) * self.zoom,
        );
        (r.width() > 20.0 && r.height() > 20.0).then_some(r)
    }

    fn mode_point(r: Rect, mode: Mode) -> Pos2 {
        Pos2::new(
            r.left() + (mode.ratio / 0.25).log(64.0) * r.width(),
            r.bottom() - mode.level * r.height(),
        )
    }

    pub(super) fn resonator_hit(&self, pos: Pos2) -> Option<(Id, usize)> {
        self.shown().rev().find_map(|e| {
            let r = self.resonator_rect(e.id)?;
            if !r.expand(8.0 * self.zoom).contains(pos) {
                return None;
            }
            e.module()?
                .modes
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    Self::mode_point(r, **a)
                        .distance(pos)
                        .total_cmp(&Self::mode_point(r, **b).distance(pos))
                })
                .map(|(i, _)| (e.id, i))
        })
    }

    pub(super) fn drag_resonator(&mut self, pos: Pos2) {
        let Some(Gesture::Resonator {
            id,
            index,
            origin,
            original,
            decay,
            ..
        }) = self.gesture
        else {
            return;
        };
        let Some(r) = self.resonator_rect(id) else {
            return;
        };
        let Some(text) = self.project.element_mut(id).and_then(Element::text_mut) else {
            return;
        };
        let Some(mut m) = parser::parse(text) else {
            return;
        };
        let dy = (pos.y - origin.y) / r.height();
        m.modes[index] = if decay {
            Mode {
                decay: (original.decay * 40.0_f32.powf(-dy)).clamp(0.1, 4.0),
                ..original
            }
        } else {
            Mode {
                ratio: (original.ratio * 64.0_f32.powf((pos.x - origin.x) / r.width()))
                    .clamp(0.25, 16.0),
                level: (original.level - dy).clamp(0.0, 1.0),
                ..original
            }
        };
        write_modes(text, &m.modes);
    }

    pub(super) fn paint_resonator(&self, painter: &egui::Painter, e: &Element) {
        let Some(r) = self.resonator_rect(e.id) else {
            return;
        };
        let m = e.module().unwrap();
        let p = painter.with_clip_rect(self.bounds(e).unwrap().shrink(4.0 * self.zoom));
        p.text(
            r.left_top() - Vec2::new(0.0, 20.0) * self.zoom,
            Align2::LEFT_TOP,
            "Drag a peak: tuning + level  ·  Shift-drag: decay",
            FontId::proportional(10.0 * self.zoom),
            super::ink::FAINT,
        );
        for ratio in [0.25_f32, 1.0, 4.0, 16.0] {
            let x = Self::mode_point(
                r,
                Mode {
                    ratio,
                    level: 0.0,
                    decay: 1.0,
                },
            )
            .x;
            super::ink::dotted(
                &p,
                Pos2::new(x, r.top()),
                Pos2::new(x, r.bottom()),
                self.zoom,
            );
            p.text(
                Pos2::new(x, r.bottom() + 7.0 * self.zoom),
                Align2::CENTER_TOP,
                format!("{ratio}×"),
                FontId::proportional(10.0 * self.zoom),
                MUTED,
            );
        }
        p.line_segment(
            [r.left_bottom(), r.right_bottom()],
            Stroke::new(1.0, super::ink::GRID),
        );
        let active = match self.gesture {
            Some(Gesture::Resonator { id, index, .. }) if id == e.id => Some(index),
            _ => self
                .context
                .pointer_hover_pos()
                .and_then(|pos| self.resonator_hit(pos))
                .filter(|(id, _)| *id == e.id)
                .map(|(_, i)| i),
        };
        for (i, mode) in m.modes.iter().enumerate() {
            let at = Self::mode_point(r, *mode);
            let ink = if active == Some(i) {
                ACCENT
            } else {
                color(MINT)
            };
            p.line_segment(
                [Pos2::new(at.x, r.bottom()), at],
                Stroke::new(1.8 * self.zoom.sqrt(), ink),
            );
            p.circle_filled(
                at,
                if active == Some(i) { 5.5 } else { 4.5 } * self.zoom,
                ink,
            );
            // A short tail encodes the mode's own decay multiplier.
            p.line_segment(
                [at, at + Vec2::new(5.0 + 5.0 * mode.decay, 8.0) * self.zoom],
                Stroke::new(1.0 * self.zoom, ink.gamma_multiply(0.5)),
            );
        }
        let detail = if let Some(i) = active {
            let mode = m.modes[i];
            format!(
                "Mode {} · {:.0} Hz · {:.0}% · {:.2} s decay",
                i + 1,
                frequency(mode, m.frequency, m.material),
                mode.level * 100.0,
                m.decay * mode.decay
            )
        } else {
            "Base ratios · Material stretches the audible tuning".into()
        };
        p.text(
            r.left_bottom() + Vec2::new(0.0, 32.0) * self.zoom,
            Align2::LEFT_TOP,
            detail,
            FontId::proportional(10.0 * self.zoom),
            if active.is_some() { ACCENT } else { MUTED },
        );
    }
}

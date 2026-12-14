use super::*;
use squigs::instruments::Note;
const KEYS: [Key; 17] = [
    Key::A,
    Key::W,
    Key::S,
    Key::E,
    Key::D,
    Key::F,
    Key::T,
    Key::G,
    Key::Y,
    Key::H,
    Key::U,
    Key::J,
    Key::K,
    Key::O,
    Key::L,
    Key::P,
    Key::Semicolon,
];
fn black(note: u8) -> bool {
    matches!(note % 12, 1 | 3 | 6 | 8 | 10)
}
impl Editor {
    pub(super) fn plus_position(&self, e: &Element) -> Option<Pos2> {
        let r = self.bounds(e)?;
        let m = e.module()?;
        let top = m
            .kind
            .parameters()
            .iter()
            .filter_map(|&param| {
                if self.parameter_menu == Some(e.id) {
                    self.ghost_rect(e.id, param)
                } else {
                    self.chip_rect(e.id, param)
                }
            })
            // A parameter row's text starts about 6 points below its rectangle's top.
            .map(|r| r.top() + 6.0 * self.zoom)
            .fold(r.top(), f32::min);
        // The ring (radius 8) sits just above whatever comes first, a row or the box, with
        // its click area (20 × 20) clear of the row below.
        Some(Pos2::new(r.center().x, top - 17.0 * self.zoom))
    }
    pub(super) fn instrument_rect(&self, id: Id) -> Option<Rect> {
        let e = self.project.element(id)?;
        let m = e.module()?;
        if !matches!(m.kind, Kind::Keyboard | Kind::PianoRoll | Kind::Pan) {
            return None;
        }
        let r = self.bounds(e)?;
        let r = Rect::from_min_max(
            r.min + Vec2::new(12., if m.kind == Kind::PianoRoll { 68. } else { 36. }) * self.zoom,
            r.max - Vec2::new(65., if m.kind == Kind::PianoRoll { 154. } else { 30. }) * self.zoom,
        );
        (r.width() > 10. && r.height() > 10.).then_some(r)
    }
    fn transpose_buttons(&self, id: Id) -> Option<[(Rect, f32, &'static str); 4]> {
        let e = self.project.element(id)?;
        if e.module()?.kind != Kind::PianoRoll {
            return None;
        }
        let bounds = self.bounds(e)?;
        Some(std::array::from_fn(|i| {
            (
                Rect::from_min_size(
                    bounds.min + Vec2::new(12. + i as f32 * 42., 36.) * self.zoom,
                    Vec2::new(38., 24.) * self.zoom,
                ),
                [-12., -1., 1., 12.][i],
                ["−12", "−1", "+1", "+12"][i],
            )
        }))
    }
    pub(super) fn transpose_hit(&self, pos: Pos2) -> Option<(Id, f32)> {
        self.shown().rev().find_map(|e| {
            self.transpose_buttons(e.id)?
                .into_iter()
                .find(|(r, _, _)| r.contains(pos))
                .map(|(_, amount, _)| (e.id, amount))
        })
    }
    pub(super) fn transpose_roll(&mut self, id: Id, amount: f32) {
        let Some(m) = self.project.element(id).and_then(Element::module) else {
            return;
        };
        let value = (m.semitones + amount).clamp(-48., 48.);
        self.finish_inline();
        let before = self.project.clone();
        Param::Semitones.write(
            self.project.element_mut(id).unwrap().text_mut().unwrap(),
            value,
        );
        self.history.record(before, &self.project);
        self.sync_graph();
    }
    fn keyboard_rects(&self, id: Id) -> Vec<(u8, Rect)> {
        let Some(r) = self.instrument_rect(id) else {
            return vec![];
        };
        let Some(m) = self.project.element(id).and_then(Element::module) else {
            return vec![];
        };
        let root = (m.root.round().clamp(0., 104.) as u8 / 12) * 12;
        let w = r.width() / 14.;
        let mut keys = vec![];
        let mut white = 0;
        for note in root..root + 24 {
            if !black(note) {
                keys.push((
                    note,
                    Rect::from_min_size(
                        Pos2::new(r.left() + white as f32 * w, r.top()),
                        Vec2::new(w - 1., r.height()),
                    ),
                ));
                white += 1;
            }
        }
        white = 0;
        for note in root..root + 24 {
            if black(note) {
                keys.push((
                    note,
                    Rect::from_min_size(
                        Pos2::new(r.left() + white as f32 * w - w * 0.31, r.top()),
                        Vec2::new(w * 0.62, r.height() * 0.62),
                    ),
                ));
            } else {
                white += 1;
            }
        }
        keys
    }
    pub(super) fn instrument_hit(&self, pos: Pos2) -> Option<(Id, Kind)> {
        self.shown().rev().find_map(|e| {
            self.instrument_rect(e.id)
                .filter(|r| r.contains(pos))
                .and_then(|_| e.module().map(|m| (e.id, m.kind)))
        })
    }
    pub(super) fn selected_keyboard(&self) -> Option<Id> {
        self.project
            .elements
            .iter()
            .find(|e| {
                self.selection.contains(&e.id)
                    && e.module().is_some_and(|m| m.kind == Kind::Keyboard)
            })
            .map(|e| e.id)
    }
    pub(super) fn perform_keyboard(&mut self, ctx: &egui::Context) {
        let enabled = ctx
            .input(|i| i.focused && !i.modifiers.command && !i.modifiers.ctrl && !i.modifiers.alt)
            && !ctx.wants_keyboard_input()
            && self.confirm.is_none()
            && self.playing;
        self.keyboard_keys
            .retain(|key| enabled && ctx.input(|i| i.key_down(*key)));
        if enabled {
            for event in ctx.input(|i| i.events.clone()) {
                if let egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    ..
                } = event
                {
                    if KEYS.contains(&key) {
                        self.keyboard_keys.retain(|k| *k != key);
                        self.keyboard_keys.push(key);
                    }
                }
            }
        }
        let selected = self.selected_keyboard();
        let mouse =
            if enabled && self.tool == Tool::Select && ctx.input(|i| i.pointer.primary_down()) {
                ctx.input(|i| i.pointer.interact_pos()).and_then(|pos| {
                    self.instrument_hit(pos)
                        .filter(|(_, k)| *k == Kind::Keyboard)
                        .and_then(|(id, _)| {
                            self.keyboard_rects(id)
                                .into_iter()
                                .rev()
                                .find(|(_, r)| r.contains(pos))
                                .map(|(n, _)| (id, n))
                        })
                })
            } else {
                None
            };
        let mut keyboards = vec![];
        if let Some(audio) = &self.audio {
            for node in self
                .graph
                .nodes
                .iter()
                .filter(|n| n.module.kind == Kind::Keyboard)
            {
                // The last one counts where only one can play.
                let notes = if let Some((_, n)) = mouse.filter(|(id, _)| *id == node.id) {
                    vec![n]
                } else if enabled && selected == Some(node.id) {
                    self.keyboard_keys
                        .iter()
                        .filter_map(|key| KEYS.iter().position(|k| k == key))
                        .map(|i| {
                            ((node.module.root.round().clamp(0., 104.) as u8 / 12) * 12 + i as u8)
                                .min(127)
                        })
                        .collect()
                } else {
                    vec![]
                };
                if let Some(monitor) = audio.monitor(node.id) {
                    keyboards.push((monitor, notes, node.module.velocity));
                }
            }
        }
        self.midi.notes.lock().unwrap().perform(keyboards);
    }
    fn roll_cell(&self, id: Id, pos: Pos2) -> Option<(usize, u8)> {
        let r = self.instrument_rect(id)?;
        let m = self.project.element(id)?.module()?;
        let len = m.length.round().clamp(1., 32.) as usize;
        let root = m.root.round().clamp(0., 104.) as u8;
        Some((
            ((pos.x - r.left()) / r.width() * len as f32)
                .floor()
                .clamp(0., (len - 1) as f32) as usize,
            root + ((r.bottom() - pos.y) / r.height() * 24.)
                .floor()
                .clamp(0., 23.) as u8,
        ))
    }
    fn note_rect(&self, id: Id, n: &Note) -> Option<Rect> {
        let r = self.instrument_rect(id)?;
        let m = self.project.element(id)?.module()?;
        let len = m.length.round().clamp(1., 32.);
        let root = m.root.round().clamp(0., 104.);
        let y = r.bottom() - (n.pitch as f32 - root + 1.) / 24. * r.height();
        Some(
            Rect::from_min_size(
                Pos2::new(r.left() + n.start as f32 / len * r.width(), y),
                Vec2::new(n.length as f32 / len * r.width(), r.height() / 24.),
            )
            .shrink(0.7 * self.zoom),
        )
    }
    pub(super) fn erase_roll(&mut self, id: Id, pos: Pos2) {
        let Some(m) = self.project.element(id).and_then(Element::module) else {
            return;
        };
        let mut roll = (*m.roll).clone();
        if let Some(index) = roll
            .notes
            .iter()
            .rposition(|n| self.note_rect(id, n).is_some_and(|r| r.contains(pos)))
        {
            let before = self.project.clone();
            roll.notes.remove(index);
            roll.write(self.project.element_mut(id).unwrap().text_mut().unwrap());
            self.history.record(before, &self.project);
            self.sync_graph();
        }
    }
    pub(super) fn start_roll(&mut self, ctx: &egui::Context, id: Id, pos: Pos2) {
        let Some(m) = self.project.element(id).and_then(Element::module) else {
            return;
        };
        let Some((step, pitch)) = self.roll_cell(id, pos) else {
            return;
        };
        let before = self.project.clone();
        let mut roll = (*m.roll).clone();
        let hit = roll
            .notes
            .iter()
            .enumerate()
            .rev()
            .find(|(_, n)| self.note_rect(id, n).is_some_and(|r| r.contains(pos)))
            .map(|(i, _)| i);
        if ctx.input(|i| i.modifiers.alt) {
            if let Some(i) = hit {
                roll.notes.remove(i);
                roll.write(self.project.element_mut(id).unwrap().text_mut().unwrap());
                self.history.record(before, &self.project);
            }
            return;
        }
        let index = if let Some(i) = hit {
            i
        } else {
            if roll.notes.len() >= 128 {
                return;
            }
            roll.notes.push(Note {
                start: step,
                length: 1,
                pitch,
                velocity: 0.8,
            });
            roll.notes.len() - 1
        };
        let original = roll.notes[index].clone();
        let mode = if ctx.input(|i| i.modifiers.shift) {
            2
        } else if hit.is_none()
            || self
                .note_rect(id, &original)
                .is_some_and(|r| pos.x > r.right() - 6. * self.zoom)
        {
            1
        } else {
            0
        };
        roll.write(self.project.element_mut(id).unwrap().text_mut().unwrap());
        self.selection = [id].into_iter().collect();
        self.gesture = Some(Gesture::Roll {
            id,
            index,
            mode,
            origin: pos,
            original,
            before,
        });
    }
    pub(super) fn drag_roll(&mut self, pos: Pos2) {
        let Some(Gesture::Roll {
            id,
            index,
            mode,
            origin,
            original,
            ..
        }) = &self.gesture
        else {
            return;
        };
        let (id, index, mode, origin, original) = (*id, *index, *mode, *origin, original.clone());
        let Some(r) = self.instrument_rect(id) else {
            return;
        };
        let m = self.project.element(id).unwrap().module().unwrap();
        let len = m.length.round().clamp(1., 32.) as usize;
        let dx = ((pos.x - origin.x) / r.width() * len as f32).round() as isize;
        let dy = ((origin.y - pos.y) / r.height() * 24.).round() as i32;
        let mut roll = (*m.roll).clone();
        let Some(n) = roll.notes.get_mut(index) else {
            return;
        };
        match mode {
            1 => {
                n.length = (original.length as isize + dx)
                    .clamp(1, (len - original.start.min(len - 1)) as isize)
                    as usize
            }
            2 => {
                n.velocity =
                    (original.velocity + (origin.y - pos.y) / (100. * self.zoom)).clamp(0., 1.)
            }
            _ => {
                n.length = n.length.min(len);
                n.start =
                    (original.start as isize + dx).clamp(0, (len - n.length) as isize) as usize;
                n.pitch = (original.pitch as i32 + dy).clamp(
                    m.root.round().clamp(0., 104.) as i32,
                    m.root.round().clamp(0., 104.) as i32 + 23,
                ) as u8;
            }
        }
        roll.write(self.project.element_mut(id).unwrap().text_mut().unwrap());
    }
    pub(super) fn paint_instrument(&self, p: &egui::Painter, e: &Element) {
        let Some(r) = self.instrument_rect(e.id) else {
            return;
        };
        let Some(m) = e.module() else {
            return;
        };
        let p = p.with_clip_rect(self.bounds(e).unwrap().shrink(4. * self.zoom));
        let monitor = self.audio.as_ref().and_then(|a| a.monitor(e.id));
        if m.kind == Kind::Keyboard {
            for (note, key) in self.keyboard_rects(e.id) {
                let active = monitor.as_ref().is_some_and(|m| {
                    m.value(Output::Gate) > 0. && m.value(Output::Raw).round() as u8 == note
                });
                // Outlined white keys, solid black keys, the played key in lilac.
                if black(note) {
                    p.rect_filled(key, 2., if active { ACCENT } else { color(INK) });
                } else {
                    p.rect_filled(key.shrink(0.5), 3., if active { ACCENT } else { BG });
                    p.rect_stroke(
                        key.shrink(0.5),
                        3.,
                        Stroke::new(1.1, color(INK)),
                        StrokeKind::Inside,
                    );
                }
                if note % 12 == 0 {
                    p.text(
                        key.center_bottom() - Vec2::new(0., 5. * self.zoom),
                        Align2::CENTER_BOTTOM,
                        squigs::sequence::note_name(note as f32),
                        FontId::proportional(9. * self.zoom),
                        if active { BG } else { MUTED },
                    );
                }
            }
            p.text(
                r.center_bottom() + Vec2::new(0., 8. * self.zoom),
                Align2::CENTER_TOP,
                "Play · click keys or select + A W S E D F T G Y H U J K",
                FontId::proportional(9. * self.zoom),
                ink::FAINT,
            );
        } else if m.kind == Kind::PianoRoll {
            if let Some(buttons) = self.transpose_buttons(e.id) {
                for (rect, _, label) in buttons {
                    p.rect_stroke(
                        rect,
                        rect.height() * 0.5,
                        Stroke::new(1., ink::GRID),
                        StrokeKind::Inside,
                    );
                    p.text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        label,
                        FontId::proportional(12. * self.zoom),
                        color(INK),
                    );
                }
                p.text(
                    buttons[3].0.right_center() + Vec2::new(10., 0.) * self.zoom,
                    Align2::LEFT_CENTER,
                    format!("Transpose {:+.0} st", m.semitones),
                    FontId::proportional(11. * self.zoom),
                    MUTED,
                );
            }
            let len = m.length.round().clamp(1., 32.) as usize;
            let root = m.root.round().clamp(0., 104.) as u8;
            for row in 0..24 {
                let y = r.bottom() - r.height() * (row + 1) as f32 / 24.;
                let cell = Rect::from_min_size(
                    Pos2::new(r.left(), y),
                    Vec2::new(r.width(), r.height() / 24.),
                );
                if black(root + row) {
                    p.rect_filled(cell, 0., Color32::from_rgb(24, 25, 29));
                }
                if (root + row).is_multiple_of(12) {
                    p.text(
                        cell.left_center() + Vec2::new(2., 0.),
                        Align2::LEFT_CENTER,
                        squigs::sequence::note_name((root + row) as f32),
                        FontId::proportional(8. * self.zoom),
                        MUTED,
                    );
                }
            }
            for step in 0..=len {
                let x = r.left() + r.width() * step as f32 / len as f32;
                let (a, b) = (Pos2::new(x, r.top()), Pos2::new(x, r.bottom()));
                if step % 4 == 0 {
                    p.line_segment([a, b], Stroke::new(1., ink::GRID));
                } else {
                    ink::dotted(&p, a, b, self.zoom);
                }
            }
            let grid = p.with_clip_rect(r);
            for n in &m.roll.notes {
                if let Some(rect) = self.note_rect(e.id, n) {
                    let rect = rect.shrink2(Vec2::new(1. * self.zoom, 0.));
                    grid.rect_filled(
                        rect,
                        rect.height() * 0.4,
                        color(MINT).gamma_multiply(0.45 + 0.55 * n.velocity),
                    );
                }
            }
            if self.playing {
                if let Some(m) = monitor {
                    let x = r.left() + m.value(Output::Phase) * r.width();
                    grid.line_segment(
                        [Pos2::new(x, r.top()), Pos2::new(x, r.bottom())],
                        Stroke::new(1.5, ACCENT),
                    );
                }
            }
            p.text(r.center_bottom()+Vec2::new(0.,8.*self.zoom),Align2::CENTER_TOP,"Click to add · drag to move · right edge: length · Shift-drag: velocity · Double-click / Option-click: erase",FontId::proportional(9.*self.zoom),ink::FAINT);
        } else if m.kind == Kind::Pan {
            // A thin line from the centre to a lilac dot, the value under the middle.
            let y = r.center().y - 4. * self.zoom;
            p.line_segment(
                [Pos2::new(r.left(), y), Pos2::new(r.right(), y)],
                Stroke::new(1.4, ink::GRID),
            );
            p.line_segment(
                [
                    Pos2::new(r.center().x, y - 6. * self.zoom),
                    Pos2::new(r.center().x, y + 6. * self.zoom),
                ],
                Stroke::new(1., ink::FAINT),
            );
            let x = r.left() + (m.pan.clamp(-1., 1.) + 1.) * 0.5 * r.width();
            p.line_segment(
                [Pos2::new(r.center().x, y), Pos2::new(x, y)],
                Stroke::new(2. * self.zoom.sqrt(), ACCENT),
            );
            p.circle_filled(Pos2::new(x, y), 6. * self.zoom, ACCENT);
            let below = r.bottom() - 1. * self.zoom;
            for (at, align, text) in [
                (
                    Pos2::new(r.left(), below),
                    Align2::LEFT_BOTTOM,
                    "L".to_owned(),
                ),
                (
                    Pos2::new(r.right(), below),
                    Align2::RIGHT_BOTTOM,
                    "R".to_owned(),
                ),
            ] {
                p.text(
                    at,
                    align,
                    text,
                    FontId::proportional(10. * self.zoom),
                    MUTED,
                );
            }
            p.text(
                Pos2::new(r.center().x, below),
                Align2::CENTER_BOTTOM,
                Param::Pan.format_value(&m),
                FontId::proportional(11. * self.zoom),
                color(INK),
            );
        }
    }
}

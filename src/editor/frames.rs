use super::*;
use squigs::frames::{Port, Side};

impl Editor {
    /// Everything that isn't inside a collapsed frame.
    pub(super) fn shown(&self) -> impl DoubleEndedIterator<Item = &Element> {
        let hidden = self.project.hidden();
        self.project
            .elements
            .iter()
            .filter(move |e| !hidden.contains(&e.id))
    }
    /// An open frame is taken by its name or its edge; its inside belongs to the boxes.
    pub(super) fn frame_hit(&self, e: &Element, pos: Pos2) -> bool {
        let Some(r) = self.bounds(e) else {
            return false;
        };
        if e.is_collapsed() {
            return r.expand(4.0).contains(pos);
        }
        let name = Rect::from_min_size(
            r.min,
            Vec2::new(r.width(), squigs::frames::HEADER * 0.8 * self.zoom),
        );
        r.expand(8.0).contains(pos) && (name.contains(pos) || !r.shrink(8.0).contains(pos))
    }
    /// The way into or out of a collapsed frame nearest to a point on it.
    pub(super) fn port_at(&self, point: Point, output: bool) -> Option<Port> {
        let pos = self.screen(point);
        let frame = self
            .shown()
            .rev()
            .find(|e| e.is_collapsed() && self.frame_hit(e, pos))?;
        self.project
            .ports(frame.id)
            .into_iter()
            .filter(|p| p.is_output() == output)
            .filter_map(|p| {
                let at = self.project.port_position(p.id, p.side)?;
                Some((p, self.screen(at).distance(pos)))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(port, _)| port)
    }
    pub(super) fn toggle_frames(&mut self) {
        let frames: Vec<Id> = self
            .project
            .elements
            .iter()
            .filter(|e| e.group.is_some() && self.selection.contains(&e.id))
            .map(|e| e.id)
            .collect();
        if frames.is_empty() {
            return;
        }
        self.close_inspector();
        let before = self.project.clone();
        for id in frames {
            self.project.toggle_frame(id);
        }
        self.history.record(before, &self.project);
        let hidden = self.project.hidden();
        self.selection.retain(|id| !hidden.contains(id));
        self.parameter_menu = None;
    }
    pub(super) fn frame_selection(&mut self) {
        self.close_inspector();
        let before = self.project.clone();
        if let Some(id) = self.project.frame_around(&self.selection, "FRAME") {
            self.history.record(before, &self.project);
            self.selection = [id].into();
            self.edit_label(id);
        }
    }
    pub(super) fn paint_frame(&self, p: &egui::Painter, e: &Element) {
        let (Some(r), Drawing::Rectangle { text, .. }) = (self.bounds(e), &e.drawing) else {
            return;
        };
        if !r.expand(180.0 * self.zoom).intersects(self.canvas) {
            return;
        }
        let ink = color(e.color);
        let editing = self.canvas_label && self.inspector == Some(e.id);
        let mut name = text.lines().next().unwrap_or("").to_owned();
        let voices = e.group.as_ref().map_or(0, |g| g.voices);
        if voices > 1 {
            name.push_str(&format!("  ×{voices}"));
        }
        if e.is_collapsed() {
            p.rect_filled(r, 9.0 * self.zoom, BG);
            rough_rect(p, r, Stroke::new(1.6 * self.zoom.sqrt(), ink), e.id);
            rough_rect(
                p,
                r.shrink(4.0 * self.zoom),
                Stroke::new(0.8, ink.gamma_multiply(0.5)),
                e.id + 1,
            );
        } else {
            p.rect_filled(r, 9.0 * self.zoom, ink.gamma_multiply(0.03));
            rough_rect(p, r, Stroke::new(1.2, ink.gamma_multiply(0.6)), e.id);
        }
        if !editing {
            p.with_clip_rect(r).text(
                r.left_top() + Vec2::new(14.0, 9.0) * self.zoom,
                Align2::LEFT_TOP,
                name,
                sketch_font(24.0 * self.zoom),
                ink,
            );
        }
        if e.is_collapsed() {
            for port in self.project.ports(e.id) {
                self.paint_port(p, port);
            }
        }
        if self.selection.contains(&e.id) {
            let r = r.expand(7.0);
            p.rect_stroke(r, 3.0, Stroke::new(1.0, ACCENT), StrokeKind::Outside);
            p.rect_filled(
                Rect::from_center_size(r.right_bottom(), Vec2::splat(6.0)),
                1.0,
                ACCENT,
            );
        }
    }
    fn paint_port(&self, p: &egui::Painter, port: Port) {
        let (Some(inner), Some(at)) = (
            self.project.element(port.id),
            self.project.port_position(port.id, port.side),
        ) else {
            return;
        };
        let at = self.screen(at);
        let module = inner.module();
        let name = module.as_ref().map_or("", |m| m.kind.name());
        let font = FontId::proportional(11.0 * self.zoom);
        match port.side {
            Side::Output(output) => {
                p.circle_filled(at, 4.0 * self.zoom.sqrt(), color(INK));
                let label = module.map_or("", |m| m.kind.output_label(output));
                p.text(
                    at - Vec2::new(9.0, 0.0) * self.zoom,
                    Align2::RIGHT_CENTER,
                    label,
                    font,
                    color(MINT),
                );
            }
            Side::Body => {
                p.circle_stroke(at, 4.0 * self.zoom.sqrt(), Stroke::new(1.0, color(INK)));
                p.text(
                    at + Vec2::new(9.0, 0.0) * self.zoom,
                    Align2::LEFT_CENTER,
                    name,
                    font,
                    color(MINT),
                );
            }
            Side::Parameter(param) => {
                if let Some(r) = self.chip_rect(port.id, param) {
                    self.paint_chip(p, inner, param, r);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor() -> Editor {
        let mut e = Editor::create(egui::Context::default());
        e.project = squigs::recipes::build("A first voice").unwrap();
        e.zoom = 1.0;
        e.pan = Vec2::ZERO;
        e.canvas = Rect::from_min_size(Pos2::ZERO, Vec2::new(2000.0, 1500.0));
        e.selection = e.project.elements.iter().take(2).map(|e| e.id).collect();
        let _ = e.context.run(Default::default(), |_| {});
        e.frame_selection();
        e.close_inspector();
        e.sync_graph();
        e
    }
    fn frame(e: &Editor) -> Element {
        e.project
            .elements
            .iter()
            .find(|e| e.group.is_some())
            .unwrap()
            .clone()
    }

    #[test]
    fn a_frame_moves_copies_and_deletes_its_contents_in_one_step_each() {
        let mut e = editor();
        let f = frame(&e);
        let start = e.project.clone();
        assert_eq!(f.group.as_ref().unwrap().members.len(), 2);
        e.selection = [f.id].into();
        let Drawing::Rectangle { position, .. } = f.drawing else {
            panic!()
        };
        let grip = e.screen([position[0] + 100.0, position[1] + 5.0]);
        e.begin_drag(&e.context.clone(), grip);
        e.update_drag(grip + Vec2::new(40.0, 30.0));
        e.end_drag(&e.context.clone());
        for id in f.group.as_ref().unwrap().members.iter().chain([&f.id]) {
            let (a, b) = (start.element(*id).unwrap(), e.project.element(*id).unwrap());
            let (a, b) = (a.center().unwrap(), b.center().unwrap());
            assert_eq!([b[0] - a[0], b[1] - a[1]], [40.0, 30.0]);
        }
        e.undo();
        assert_eq!(e.project, start);
        e.selection = [f.id].into();
        e.copy(&e.context.clone(), false);
        e.paste(&e.context.clone(), None);
        let cable = |p: &Project| {
            p.elements
                .iter()
                .filter(|e| matches!(e.drawing, Drawing::Arrow { .. }))
                .count()
        };
        assert_eq!(e.project.elements.len(), start.elements.len() + 4);
        assert_eq!(cable(&e.project), cable(&start) + 1);
        e.undo();
        assert_eq!(e.project, start);
        e.selection = [f.id].into();
        e.delete();
        for id in &f.group.as_ref().unwrap().members {
            assert!(e.project.element(*id).is_none());
        }
        e.undo();
        assert_eq!(e.project, start);
    }

    #[test]
    fn collapsed_contents_cannot_be_touched_but_ports_can() {
        let mut e = editor();
        let f = frame(&e);
        let members = f.group.unwrap().members;
        let inside = e.project.element(members[0]).unwrap().center().unwrap();
        e.selection = [f.id].into();
        let start = e.project.clone();
        e.toggle_frames();
        e.sync_graph();
        assert!(frame(&e).is_collapsed());
        assert_ne!(e.hit(inside), Some(members[0]));
        assert_eq!(e.rect_hit(inside), None);
        // The output that left the frame can still be dragged from.
        let port = e
            .project
            .ports(f.id)
            .into_iter()
            .find(|p| p.is_output())
            .unwrap();
        let at = e.project.port_position(port.id, port.side).unwrap();
        assert_eq!(e.output_hit(e.screen(at)), Some((port.id, Output::Main)));
        assert_eq!(e.source_at([at[0] - 60.0, at[1]]), Some(port.id));
        // Parameter ports take cables and are dragged like any blue box.
        let param = e
            .project
            .ports(f.id)
            .into_iter()
            .find_map(|p| match p.side {
                Side::Parameter(param) => Some((p.id, param)),
                _ => None,
            })
            .unwrap();
        let r = e.chip_rect(param.0, param.1).unwrap();
        let target = e.target_at(e.world(r.center()));
        assert_eq!(
            (target.attached, target.parameter),
            (Some(param.0), Some(param.1))
        );
        e.undo();
        assert_eq!(e.project, start);
        e.redo();
        assert!(frame(&e).is_collapsed());
    }

    #[test]
    fn frames_paint_open_and_collapsed() {
        let mut e = editor();
        let ctx = e.context.clone();
        for _ in 0..2 {
            let output = ctx.run(Default::default(), |ctx| {
                let p = ctx.layer_painter(egui::LayerId::background());
                for element in e.shown() {
                    e.paint_element(&p, element);
                }
            });
            assert!(!output.shapes.is_empty());
            e.selection = [frame(&e).id].into();
            e.toggle_frames();
            e.sync_graph();
        }
    }
}

use super::*;

impl Editor {
    fn session_path() -> Option<PathBuf> {
        let home = std::env::var_os("HOME")?;
        Some(PathBuf::from(home).join(".squigs/last-session.json"))
    }
    pub(super) fn restore_session(&mut self) {
        let Some(path) = Self::session_path() else {
            return;
        };
        self.restore_session_file(&path);
    }
    fn restore_session_file(&mut self, path: &std::path::Path) {
        let Ok(data) = std::fs::read_to_string(path) else {
            return;
        };
        let Ok((path, snapshot)) = serde_json::from_str::<(Option<PathBuf>, String)>(&data) else {
            return;
        };
        if let Some(path) = path {
            if self.open_initial(&path).is_ok() {
                return;
            }
        }
        if let Ok(project) = project::decode(&snapshot) {
            self.project = project;
            self.saved = self.project.clone();
            self.path = None;
            self.sync_graph();
        }
    }
    pub(super) fn store_session(&self) {
        let Some(path) = Self::session_path() else {
            return;
        };
        self.store_session_file(&path);
    }
    fn store_session_file(&self, path: &std::path::Path) {
        let snapshot = if self.path.is_some() {
            &self.saved
        } else {
            &self.project
        };
        let Ok(snapshot) = serde_json::to_string(snapshot) else {
            return;
        };
        let Ok(data) = serde_json::to_string(&(self.path.clone(), snapshot)) else {
            return;
        };
        let result = (|| -> std::io::Result<()> {
            std::fs::create_dir_all(path.parent().unwrap())?;
            let temp = path.with_extension("tmp");
            std::fs::write(&temp, data)?;
            std::fs::rename(temp, path)
        })();
        if let Err(error) = result {
            eprintln!("Could not remember last project: {error}");
        }
    }
    pub(super) fn paint_control(&self, p: &egui::Painter, e: &Element, r: Rect, value: f32) {
        let text = match &e.drawing {
            Drawing::Rectangle { text, .. } => text.as_str(),
            _ => "",
        };
        let name = text.lines().next().unwrap_or("").trim().to_uppercase();
        let value = value.clamp(0., 1.);
        if name == "TOGGLE" {
            p.rect_filled(
                r.shrink(12. * self.zoom),
                8.,
                if value >= 0.5 {
                    color(MINT)
                } else {
                    MUTED.gamma_multiply(0.3)
                },
            );
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                if value >= 0.5 { "ON" } else { "OFF" },
                FontId::proportional(18. * self.zoom),
                Color32::WHITE,
            );
        } else if name == "FADER" || name == "SLIDER" {
            let x = r.center().x;
            p.line_segment(
                [Pos2::new(x, r.top()), Pos2::new(x, r.bottom())],
                Stroke::new(3. * self.zoom, MUTED),
            );
            p.rect_filled(
                Rect::from_center_size(
                    Pos2::new(x, r.bottom() - value * r.height()),
                    Vec2::new(34., 10.) * self.zoom,
                ),
                3.,
                color(PARAMETER),
            );
        } else {
            let radius = r.width().min(r.height()) * 0.36;
            p.circle_stroke(r.center(), radius, Stroke::new(3. * self.zoom, MUTED));
            let angle = std::f32::consts::PI * (0.75 + value * 1.5);
            p.line_segment(
                [r.center(), r.center() + Vec2::angled(angle) * radius],
                Stroke::new(3. * self.zoom, color(PARAMETER)),
            );
        }
        p.text(
            r.center_bottom() + Vec2::new(0., 5. * self.zoom),
            Align2::CENTER_TOP,
            format!("{value:.3}"),
            FontId::proportional(10. * self.zoom),
            Color32::WHITE,
        );
    }
    fn step_plus(&self, id: Id) -> Option<Pos2> {
        let e = self.project.element(id)?;
        (e.module()?.kind == Kind::Steps)
            .then_some(self.bounds(e)?.center_bottom() - Vec2::new(0., 12.) * self.zoom)
    }
    fn row_rect(&self, id: Id, row: usize) -> Option<Rect> {
        let r = self.pattern_rect(id)?;
        Some(Rect::from_min_size(
            Pos2::new(r.left(), r.bottom() + (8. + row as f32 * 40.) * self.zoom),
            Vec2::new(r.width(), 32. * self.zoom),
        ))
    }
    pub(super) fn paint_step_rows(&self, p: &egui::Painter, e: &Element) {
        let Some(m) = e.module().filter(|m| m.kind == Kind::Steps) else {
            return;
        };
        for (row, cells) in m.step_rows.iter().enumerate() {
            let r = self.row_rect(e.id, row).unwrap();
            let len = m.length.round().clamp(1., 32.) as usize;
            for (i, on) in cells.iter().take(len).enumerate() {
                let cell = Rect::from_min_size(
                    r.min + Vec2::new(r.width() * i as f32 / len as f32, 0.),
                    Vec2::new(r.width() / len as f32, r.height()),
                )
                .shrink(2.0);
                p.rect_filled(
                    cell,
                    2.,
                    if *on {
                        color(MINT).gamma_multiply(0.75)
                    } else {
                        Color32::from_rgb(30, 34, 40)
                    },
                );
                p.rect_stroke(cell, 2., Stroke::new(1., MUTED), StrokeKind::Inside);
                p.text(
                    cell.center(),
                    Align2::CENTER_CENTER,
                    (i + 1).to_string(),
                    FontId::proportional(11.0 * self.zoom),
                    color(INK),
                );
            }
        }
        if m.step_rows.len() < 7 {
            p.text(
                self.step_plus(e.id).unwrap(),
                Align2::CENTER_CENTER,
                "+",
                FontId::proportional(23. * self.zoom),
                Color32::WHITE,
            );
        }
    }
    pub(super) fn click_step_rows(&mut self, pos: Pos2) -> bool {
        let hit = self.project.elements.iter().rev().find_map(|e| {
            let m = e.module()?;
            if m.kind != Kind::Steps {
                return None;
            }
            if m.step_rows.len() < 7 && self.step_plus(e.id)?.distance(pos) <= 12. * self.zoom {
                return Some((e.id, None));
            }
            m.step_rows.iter().enumerate().find_map(|(row, _)| {
                let r = self.row_rect(e.id, row)?;
                if !r.contains(pos) {
                    return None;
                }
                let len = m.length.round().clamp(1., 32.) as usize;
                Some((
                    e.id,
                    Some((
                        row,
                        (((pos.x - r.left()) / r.width() * len as f32) as usize).min(len - 1),
                    )),
                ))
            })
        });
        let Some((id, cell)) = hit else {
            return false;
        };
        let before = self.project.clone();
        let e = self.project.element_mut(id).unwrap();
        let m = e.module().unwrap();
        let mut rows = (*m.step_rows).clone();
        if let Some((row, i)) = cell {
            rows[row][i] = !rows[row][i];
        } else {
            rows.push([false; 32]);
            if let Drawing::Rectangle { size, .. } = &mut e.drawing {
                size[1] += 40.;
            }
        }
        let text = e.text_mut().unwrap();
        let mut lines: Vec<String> = text
            .lines()
            .filter(|s| !s.trim().to_uppercase().starts_with("ROW "))
            .map(str::to_owned)
            .collect();
        for row in rows {
            lines.push(format!(
                "ROW {}",
                row.iter()
                    .map(|v| if *v { "1" } else { "0" })
                    .collect::<Vec<_>>()
                    .join(" ")
            ));
        }
        *text = lines.join("\n");
        self.history.record(before, &self.project);
        self.sync_graph();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn session_reopens_saved_file_and_falls_back_when_missing() {
        let dir = std::env::temp_dir().join(format!("squigs-session-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let sketch = dir.join("sketch.exaclibre");
        let session = dir.join("session.json");
        let mut e = Editor::create(egui::Context::default(), false);
        e.project = Project::empty();
        e.project.title = "Last project".into();
        e.saved = e.project.clone();
        e.path = Some(sketch.clone());
        project::save(&sketch, &e.project).unwrap();
        e.store_session_file(&session);
        let mut restored = Editor::create(egui::Context::default(), false);
        restored.restore_session_file(&session);
        assert_eq!(restored.path, Some(sketch.clone()));
        assert_eq!(restored.project, e.project);
        std::fs::remove_file(sketch).unwrap();
        restored.restore_session_file(&session);
        assert_eq!(restored.path, None);
        assert_eq!(restored.project, e.project);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn row_cells_and_outputs_align_without_footer_overlap() {
        for count in [4, 8, 16, 32] {
            for rows in [1, 4, 8] {
                let mut e = Editor::create(egui::Context::default(), false);
                e.project = Project::empty();
                e.canvas = Rect::from_min_size(Pos2::ZERO, Vec2::new(1200., 800.));
                e.pan = Vec2::ZERO;
                let mut text = format!(
                    "STEPS\nLENGTH {count}\nGATES {}",
                    vec!["0"; count].join(" ")
                );
                for _ in 1..rows {
                    text.push_str("\nROW 0 1 0 1");
                }
                let id = e.project.add(
                    Drawing::Rectangle {
                        position: [100., 180.],
                        size: [360., 170. + 40. * (rows - 1) as f32],
                        text,
                    },
                    INK,
                );
                let first = e.pattern_rect(id).unwrap();
                let main = e.screen(e.project.output_position(id, Output::Main).unwrap());
                assert!((main.y - first.center().y).abs() < 0.01);
                let mut previous = first;
                for row in 0..rows - 1 {
                    let r = e.row_rect(id, row).unwrap();
                    assert!((r.top() - previous.bottom() - 8. * e.zoom).abs() < 0.01);
                    let port = e.project.element(id).unwrap().module().unwrap().outputs()[5 + row];
                    let output = e.screen(e.project.output_position(id, port).unwrap());
                    assert!((output.y - r.center().y).abs() < 0.01);
                    assert!((r.width() - first.width()).abs() < 0.01);
                    previous = r;
                }
                let bounds = e.bounds(e.project.element(id).unwrap()).unwrap();
                assert!(previous.bottom() < bounds.bottom() - 65. * e.zoom);
                for i in 0..count {
                    assert!(first.contains(Editor::gate_cell(first, count, i).center()));
                }
            }
        }
    }
    #[test]
    fn rows_grow_box_add_ports_and_roundtrip_with_undo() {
        let mut e = Editor::create(egui::Context::default(), false);
        e.project = Project::empty();
        e.canvas = Rect::from_min_size(Pos2::ZERO, Vec2::new(1200., 800.));
        e.pan = Vec2::ZERO;
        let id = e.project.add(
            Drawing::Rectangle {
                position: [100., 180.],
                size: module_size(Kind::Steps),
                text: "STEPS\nGATES 1 0 1 0".into(),
            },
            INK,
        );
        let original = e.project.clone();
        let grid = e.pattern_rect(id).unwrap();
        assert!(e.click_step_rows(e.step_plus(id).unwrap()));
        assert_eq!(e.pattern_rect(id).unwrap(), grid);
        assert!(e.project.output_position(id, Output::Row2).is_some());
        assert!(e.project.output_position(id, Output::Row3).is_none());
        assert!(e.click_step_rows(e.row_rect(id, 0).unwrap().left_center() + Vec2::new(2., 0.)));
        assert!(e.project.element(id).unwrap().module().unwrap().step_rows[0][0]);
        let loaded = project::decode(&serde_json::to_string(&e.project).unwrap()).unwrap();
        assert_eq!(loaded, e.project);
        e.undo();
        e.undo();
        assert_eq!(e.project, original);
    }
}

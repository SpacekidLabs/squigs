use super::*;
use squigs::lesson;

impl Editor {
    /// The first sketch, only for someone who has nothing that could be reopened.
    pub(super) fn greet(&mut self) {
        if let Some(session) = Self::session_path() {
            self.greet_without(&session);
        }
    }
    fn greet_without(&mut self, session: &std::path::Path) {
        // A session that can't be read is still one.
        let returning = !matches!(session.try_exists(), Ok(false));
        if returning || !self.settings.recent.is_empty() || !self.recovered.is_empty() {
            return;
        }
        self.project = lesson::sketch();
        self.saved = self.project.clone();
        self.path = None;
        self.fitted = false;
        self.lesson = Some(0);
        self.sync_graph();
    }
    pub(super) fn lesson_ui(&mut self, ctx: &egui::Context) {
        let Some(step) = self.lesson else {
            return;
        };
        let step = lesson::follow(step, &self.project, &self.graph, self.playing);
        self.lesson = Some(step);
        let finished = step >= lesson::STEPS.len();
        let mut close = false;
        egui::Area::new("lesson".into())
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(self.canvas.center_bottom() - Vec2::new(0.0, 18.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                floating_frame().inner_margin(14).show(ui, |ui| {
                    ui.set_width(440.0f32.min(self.canvas.width() - 60.0).max(120.0));
                    let place = if finished {
                        "DONE".to_owned()
                    } else {
                        format!("{} OF {}", step + 1, lesson::STEPS.len())
                    };
                    ui.label(egui::RichText::new(place).size(10.0).color(MUTED));
                    let text = lesson::STEPS.get(step).unwrap_or(&lesson::DONE);
                    ui.label(egui::RichText::new(*text).size(16.0));
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if finished {
                            close = ui.button("Close").clicked();
                        } else {
                            if ui.button("Skip this").clicked() {
                                self.lesson = Some(step + 1);
                            }
                            close = ui.button("Close the lesson").clicked();
                        }
                    });
                });
            });
        if close {
            self.lesson = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_newcomer_is_greeted() {
        let dir = std::env::temp_dir().join(format!("squigs-first-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let session = dir.join("last-session.json");
        let editor = || Editor::create(egui::Context::default());

        let mut e = editor();
        e.greet_without(&session);
        assert_eq!(e.lesson, Some(0));
        assert_eq!(e.project, lesson::sketch());
        assert!(!e.dirty() && e.path.is_none());
        assert!(!session.exists(), "nothing is written");

        // Someone who comes back gets what was there, even if it can't be read.
        let mut old = editor();
        old.project = Project::empty();
        old.project.title = "Mine".into();
        old.store_session_file(&session);
        let before = std::fs::read(&session).unwrap();
        let mut e = editor();
        e.restore_session_file(&session);
        e.greet_without(&session);
        assert!(e.lesson.is_none());
        assert_eq!(e.project, old.project);
        assert_eq!(std::fs::read(&session).unwrap(), before);
        std::fs::write(&session, "broken").unwrap();
        let mut e = editor();
        let shown = e.project.clone();
        e.restore_session_file(&session);
        e.greet_without(&session);
        assert!(e.lesson.is_none() && e.project == shown);

        std::fs::remove_file(&session).unwrap();
        let mut e = editor();
        e.settings.recent.push(dir.join("a.squigs"));
        e.greet_without(&session);
        assert!(e.lesson.is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }
}

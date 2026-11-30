//! CPU load in the title bar and the costliest boxes in Settings.
use super::{Editor, MUTED};
use eframe::egui::{self, Vec2};
use squigs::model::{Drawing, Id};

/// How long a dropout stays visible, in seconds.
const WARNING: f64 = 4.0;

pub(super) fn load_label(load: f32, dropped: bool) -> String {
    let percent = (load * 100.0).round().clamp(0.0, 999.0);
    if dropped {
        format!("Dropout · CPU {percent}%")
    } else {
        format!("CPU {percent}%")
    }
}

/// Boxes with their share of the available time, costliest first.
pub(super) fn costliest(
    costs: impl Iterator<Item = (Id, f32)>,
    rate: f32,
    count: usize,
) -> Vec<(Id, f32)> {
    let mut costs: Vec<_> = costs
        .map(|(id, nanos)| (id, nanos * 1e-9 * rate))
        .filter(|(_, share)| share.is_finite() && *share > 0.0)
        .collect();
    costs.sort_by(|a, b| b.1.total_cmp(&a.1));
    costs.truncate(count);
    costs
}

impl Editor {
    /// The load while playing, and whether to warn.
    pub(super) fn load_text(&mut self, ctx: &egui::Context) -> Option<(String, bool)> {
        let audio = self.audio.as_ref()?;
        let now = ctx.input(|i| i.time);
        let dropouts = audio.dropouts();
        if dropouts != self.dropouts.0 {
            // A new device starts counting from zero again.
            let more = dropouts > self.dropouts.0;
            self.dropouts = (dropouts, if more { now } else { f64::NEG_INFINITY });
        }
        let dropped = now - self.dropouts.1 < WARNING;
        (self.playing || dropped).then(|| (load_label(audio.load(), dropped), dropped))
    }
    pub(super) fn costs_ui(&mut self, ui: &mut egui::Ui) {
        let Some(audio) = self.audio.as_ref().filter(|_| self.playing) else {
            return;
        };
        // Copies of a poly voice count as the box they were made from.
        let mut sums = std::collections::HashMap::new();
        for n in &self.graph.nodes {
            if let Some(monitor) = audio.monitor(n.id) {
                *sums.entry(squigs::poly::original(n.id)).or_insert(0.0) += monitor.cost();
            }
        }
        let costs = costliest(sums.into_iter(), audio.sample_rate, 5);
        if costs.is_empty() {
            return;
        }
        let dropouts = audio.dropouts();
        ui.add_space(20.0);
        ui.label(
            egui::RichText::new("COSTLIEST BOXES")
                .size(10.0)
                .color(MUTED),
        );
        let mut find = None;
        for (id, share) in costs {
            let name = self.project.element(id).and_then(|e| match &e.drawing {
                Drawing::Rectangle { text, .. } | Drawing::Text { text, .. } => {
                    text.lines().next().map(str::to_owned)
                }
                _ => None,
            });
            let label = format!("{} · {:.1}%", name.unwrap_or_default(), share * 100.0);
            if ui
                .add(egui::Button::new(label).truncate())
                .on_hover_text("Select this box")
                .clicked()
            {
                find = Some(id);
            }
        }
        if dropouts > 0 {
            ui.label(
                egui::RichText::new(format!("{dropouts} dropouts since the device opened"))
                    .size(11.0)
                    .color(MUTED),
            );
        }
        if let Some(id) = find {
            self.reveal(id);
        }
    }
    /// Selects a box and centers it.
    pub(super) fn reveal(&mut self, id: Id) {
        self.close_inspector();
        self.selection.clear();
        self.selection.insert(id);
        if let Some(center) = self.project.element(id).and_then(|e| e.center()) {
            let target = self.canvas.size() * 0.5;
            self.pan = target - Vec2::new(center[0], center[1]) * self.zoom;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use squigs::model::{Project, INK};

    #[test]
    fn costs_are_sorted_and_a_found_box_is_centered() {
        let costs = [(1, 100.0), (2, 0.0), (3, 2000.0), (4, f32::NAN), (5, 300.0)];
        let top = costliest(costs.into_iter(), 48_000.0, 2);
        assert_eq!(top.iter().map(|c| c.0).collect::<Vec<_>>(), [3, 5]);
        assert!((top[0].1 - 0.096).abs() < 1e-4);
        assert_eq!(load_label(0.034, false), "CPU 3%");
        assert_eq!(load_label(1.2, true), "Dropout · CPU 120%");

        let mut e = Editor::create(egui::Context::default());
        e.project = Project::empty();
        e.canvas = egui::Rect::from_min_size(egui::pos2(76.0, 38.0), Vec2::new(800.0, 600.0));
        let id = e.project.add(
            Drawing::Rectangle {
                position: [5000.0, -900.0],
                size: [100.0, 60.0],
                text: "REVERB".into(),
            },
            INK,
        );
        e.reveal(id);
        assert!(e.selection.contains(&id));
        assert!((e.screen([5050.0, -870.0]) - e.canvas.center()).length() < 0.01);
    }
}

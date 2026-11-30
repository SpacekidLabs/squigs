//! What the app remembers between starts, apart from sketches.
use super::Editor;
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

const RECENT: usize = 12;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    /// Latest first.
    pub recent: Vec<PathBuf>,
}

impl Settings {
    /// A missing or damaged file gives the defaults.
    fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|data| serde_json::from_str(&data).ok())
            .unwrap_or_default()
    }
    fn store(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let temp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&temp, serde_json::to_string_pretty(self)?)?;
        fs::rename(temp, path)
    }
}

impl Editor {
    pub(super) fn start_settings(&mut self) {
        if let Some(home) = std::env::var_os("HOME") {
            self.start_settings_in(PathBuf::from(home).join(".squigs/settings.json"));
        }
    }
    pub(super) fn start_settings_in(&mut self, path: PathBuf) {
        self.settings = Settings::load(&path);
        self.settings_path = Some(path);
    }
    /// Reads the file again first, so two running copies don't undo each other's changes.
    pub(super) fn change_settings(&mut self, change: impl FnOnce(&mut Settings)) {
        if let Some(path) = &self.settings_path {
            self.settings = Settings::load(path);
        }
        change(&mut self.settings);
        if let Some(path) = &self.settings_path {
            if let Err(error) = self.settings.store(path) {
                eprintln!("Could not save the settings: {error}");
            }
        }
    }
    pub(super) fn remember_sketch(&mut self, path: &Path) {
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
        if self.settings.recent.first() == Some(&path) {
            return;
        }
        self.change_settings(|s| {
            s.recent.retain(|p| *p != path);
            s.recent.insert(0, path);
            s.recent.truncate(RECENT);
        });
    }
    /// Opens after the unsaved-changes prompt. A file that is gone leaves the list
    /// with a short notice, before any prompt.
    pub(super) fn open_recent(&mut self, ctx: &egui::Context, path: PathBuf) {
        if path.is_file() {
            self.open_sketches(vec![path]);
        } else {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            self.notify(ctx, format!("{name} has been moved or deleted."));
            self.change_settings(|s| s.recent.retain(|p| *p != path));
        }
    }
    pub(super) fn recent_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.settings.recent.is_empty() {
            return;
        }
        ui.label(
            egui::RichText::new("RECENT SKETCHES")
                .size(10.0)
                .color(super::MUTED),
        );
        let mut open = None;
        egui::ScrollArea::vertical()
            .id_salt("recent-sketches")
            .max_height(260.0)
            .show(ui, |ui| {
                for path in &self.settings.recent {
                    let name = path.file_stem().unwrap_or_default().to_string_lossy();
                    if ui
                        .add(egui::Button::new(name).truncate())
                        .on_hover_text(path.display().to_string())
                        .clicked()
                    {
                        open = Some(path.clone());
                    }
                }
            });
        if let Some(path) = open {
            self.open_recent(ctx, path);
        }
        ui.add_space(16.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use squigs::{model::Project, project};

    #[test]
    fn recent_sketches_survive_a_restart_latest_first_and_missing_files_leave_quietly() {
        let dir = std::env::temp_dir().join(format!("squigs-recent-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("settings.json");
        let start = || {
            let mut e = Editor::create(egui::Context::default(), false);
            e.start_settings_in(file.clone());
            e
        };
        let sketch = |i: usize| dir.join(format!("{i}.squigs"));
        let mut e = start();
        let ctx = e.context.clone();
        for i in 0..15 {
            project::save(&sketch(i), &Project::empty()).unwrap();
            e.open_sketch(&ctx, sketch(i));
        }
        e.open_sketch(&ctx, sketch(9));
        e.open_initial(&sketch(10)).unwrap();

        let mut e = start();
        assert_eq!(e.settings.recent.len(), RECENT);
        assert_eq!(
            e.settings.recent[..3],
            [sketch(10), sketch(9), sketch(14)],
            "latest first, each once"
        );
        fs::remove_file(sketch(14)).unwrap();
        e.project.title = "Unsaved".into();
        let before = e.project.clone();
        e.open_recent(&ctx, sketch(14));
        assert!(e.confirm.is_none(), "nothing to answer for a missing file");
        assert_eq!(e.message, "14.squigs has been moved or deleted.");
        assert!(e.project == before);
        assert!(!e.settings.recent.contains(&sketch(14)));
        assert!(!start().settings.recent.contains(&sketch(14)));

        e.open_recent(&ctx, sketch(9));
        assert!(e.confirm.is_some(), "unsaved work is asked about first");
        // A failed open isn't remembered.
        e.open_sketch(&ctx, dir.join("never.squigs"));
        assert!(!e.settings.recent.contains(&dir.join("never.squigs")));
        fs::write(&file, "damaged").unwrap();
        assert_eq!(start().settings, Settings::default());
        fs::remove_dir_all(dir).unwrap();
    }
}

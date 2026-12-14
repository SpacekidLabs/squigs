//! What the app remembers between starts, apart from sketches.
use super::Editor;
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

const RECENT: usize = 12;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    /// Latest first.
    pub recent: Vec<PathBuf>,
    /// Slider position, 0–1. Recordings are not affected.
    pub volume: f32,
    /// None follows the system default.
    pub output_device: Option<String>,
    pub show_signals: bool,
    /// Module codes pinned to the top of the Modules tab, in order.
    pub pinned: Vec<String>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            recent: vec![],
            volume: 1.0,
            output_device: None,
            show_signals: true,
            pinned: ["OSC", "LPF", "LFO", "OUT"].map(String::from).to_vec(),
        }
    }
}

impl Settings {
    /// Slider position to gain: squared, so the lower half stays useful.
    pub fn gain(&self) -> f32 {
        if self.volume.is_finite() {
            self.volume.clamp(0.0, 1.0).powi(2)
        } else {
            1.0
        }
    }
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
    pub(super) fn audio_settings_ui(&mut self, ui: &mut egui::Ui) {
        let mut volume = self.settings.volume * 100.0;
        let response = ui.add(
            egui::Slider::new(&mut volume, 0.0..=100.0)
                .text("Volume")
                .suffix(" %")
                .fixed_decimals(0),
        );
        if response.changed() {
            self.settings.volume = (volume / 100.0).clamp(0.0, 1.0);
            if let Some(a) = &self.audio {
                a.set_volume(self.settings.gain());
            }
        }
        if response.drag_stopped() || (response.changed() && !response.dragged()) {
            let volume = self.settings.volume;
            self.change_settings(|s| s.volume = volume);
        }
        response.on_hover_text("How loud you hear it. Recordings keep full level.");

        let current = self.settings.output_device.clone();
        let mut choice = None;
        let combo = egui::ComboBox::from_id_salt("output-device")
            .width(190.0)
            .truncate()
            .selected_text(current.as_deref().unwrap_or("System default"))
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(current.is_none(), "System default")
                    .clicked()
                {
                    choice = Some(None);
                }
                for name in &self.devices {
                    if ui
                        .selectable_label(current.as_ref() == Some(name), name)
                        .clicked()
                    {
                        choice = Some(Some(name.clone()));
                    }
                }
            });
        if combo.response.clicked() {
            self.devices = squigs::audio::devices();
        }
        if let Some(choice) = choice.filter(|c| *c != current) {
            self.change_settings(|s| s.output_device = choice);
            self.retry_audio();
        }
        ui.label(match &self.audio {
            Some(a) if current.is_some() && !a.chosen => {
                format!("Not connected · using {}", a.device_name)
            }
            Some(a) => format!("Connected · {}", a.device_name),
            None => "Audio unavailable".into(),
        });
    }
    pub(super) fn recent_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.settings.recent.is_empty() {
            return;
        }
        super::heading(ui, "Recent");
        let mut open = None;
        egui::ScrollArea::vertical()
            .id_salt("recent-sketches")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for path in &self.settings.recent {
                    let name = path.file_stem().unwrap_or_default().to_string_lossy();
                    let row = super::Row {
                        icon: Some(super::Icon::File),
                        ..super::Row::new(&name)
                    };
                    if row
                        .show(ui, ("recent", path))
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use squigs::{model::Project, project};

    #[test]
    fn volume_and_device_are_remembered_and_old_settings_still_load() {
        let dir = std::env::temp_dir().join(format!("squigs-settings-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("settings.json");
        fs::write(&file, r#"{"recent":["/a.squigs"]}"#).unwrap();
        let mut e = Editor::create(egui::Context::default());
        e.start_settings_in(file.clone());
        assert_eq!(e.settings.gain(), 1.0, "unchanged level by default");
        e.change_settings(|s| {
            s.volume = 0.5;
            s.output_device = Some("Headphones".into());
        });
        let mut e = Editor::create(egui::Context::default());
        e.start_settings_in(file);
        assert_eq!(e.settings.volume, 0.5);
        assert_eq!(e.settings.gain(), 0.25);
        assert_eq!(e.settings.output_device.as_deref(), Some("Headphones"));
        assert_eq!(e.settings.recent, [PathBuf::from("/a.squigs")]);
        // Losing the default device stops playback and offers a retry.
        e.playing = true;
        let ctx = e.context.clone();
        e.audio_lost(&ctx, "Built-in", false);
        assert!(!e.playing && e.audio_error.is_some());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn recent_sketches_survive_a_restart_latest_first_and_missing_files_leave_quietly() {
        let dir = std::env::temp_dir().join(format!("squigs-recent-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("settings.json");
        let start = || {
            let mut e = Editor::create(egui::Context::default());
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

use super::*;
use squigs::media::{Asset, Content};
use std::{
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};

#[derive(Clone, Debug)]
struct Entry {
    path: PathBuf,
    name: String,
    directory: bool,
    bytes: u64,
    regular: bool,
}
struct Listing {
    entries: Vec<Entry>,
    truncated: bool,
}
fn list_directory(path: &Path, hidden: bool) -> Result<Listing, String> {
    let iter =
        std::fs::read_dir(path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    let mut entries = Vec::new();
    let mut truncated = false;
    for item in iter {
        let item = item.map_err(|e| e.to_string())?;
        let name = item.file_name().to_string_lossy().into_owned();
        if !hidden && name.starts_with('.') {
            continue;
        }
        if entries.len() == 10000 {
            truncated = true;
            break;
        }
        let path = item.path();
        let metadata = path.metadata().ok();
        entries.push(Entry {
            path,
            name,
            directory: metadata.as_ref().is_some_and(|m| m.is_dir()),
            regular: metadata.as_ref().is_some_and(|m| m.is_file()),
            bytes: metadata.map(|m| m.len()).unwrap_or(0),
        });
    }
    entries.sort_by(|a, b| {
        b.directory
            .cmp(&a.directory)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.path.cmp(&b.path))
    });
    Ok(Listing { entries, truncated })
}
enum Request {
    List(u64, PathBuf, bool),
    Preview(u64, PathBuf),
}
enum Reply {
    List(u64, Result<Listing, String>),
    Preview(u64, Result<Asset, String>),
}
#[derive(Clone)]
pub(super) struct FileDrag(pub PathBuf);
pub(super) struct Library {
    directory: PathBuf,
    address: String,
    history: Vec<PathBuf>,
    cursor: usize,
    entries: Vec<Entry>,
    selected: Option<Entry>,
    preview: Option<Asset>,
    texture: Option<egui::TextureHandle>,
    audio: Option<Audio>,
    audio_started: Option<Instant>,
    preview_duration: f64,
    autoplay: Option<u64>,
    filter: String,
    hidden: bool,
    pub(super) examples: bool,
    started: bool,
    loading: bool,
    preview_loading: bool,
    listing_error: Option<String>,
    preview_error: Option<String>,
    truncated: bool,
    generation: u64,
    jobs: mpsc::SyncSender<Request>,
    replies: mpsc::Receiver<Reply>,
    pending: Option<Request>,
}
impl Default for Library {
    fn default() -> Self {
        let directory = std::env::var_os("HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| PathBuf::from("/"));
        let (jobs, rx) = mpsc::sync_channel(2);
        let (tx, replies) = mpsc::sync_channel(2);
        std::thread::Builder::new()
            .name("squigs-library".into())
            .spawn(move || {
                while let Ok(job) = rx.recv() {
                    let reply = match job {
                        Request::List(id, path, hidden) => {
                            Reply::List(id, list_directory(&path, hidden))
                        }
                        Request::Preview(id, path) => Reply::Preview(id, Asset::read(&path)),
                    };
                    if tx.send(reply).is_err() {
                        break;
                    }
                }
            })
            .expect("library worker");
        Self {
            address: directory.display().to_string(),
            history: vec![directory.clone()],
            directory,
            cursor: 0,
            entries: vec![],
            selected: None,
            preview: None,
            texture: None,
            audio: None,
            audio_started: None,
            preview_duration: 0.,
            autoplay: None,
            filter: String::new(),
            hidden: false,
            examples: false,
            started: false,
            loading: false,
            preview_loading: false,
            listing_error: None,
            preview_error: None,
            truncated: false,
            generation: 0,
            jobs,
            replies,
            pending: None,
        }
    }
}
impl Library {
    fn send(&mut self, request: Request) {
        match self.jobs.try_send(request) {
            Ok(()) => self.pending = None,
            Err(mpsc::TrySendError::Full(job)) => self.pending = Some(job),
            Err(mpsc::TrySendError::Disconnected(_)) => {
                self.loading = false;
                self.preview_loading = false;
                self.listing_error = Some("File browser worker stopped. Restart Squigs.".into());
            }
        }
    }
    pub(super) fn stop_audio(&mut self) {
        self.autoplay = None;
        self.audio = None;
        self.audio_started = None;
    }
    fn clear_preview(&mut self) {
        self.stop_audio();
        self.preview = None;
        self.texture = None;
        self.preview_error = None;
        self.preview_loading = false;
    }
    fn navigate(&mut self, path: PathBuf, remember: bool) {
        let path = if path.is_absolute() {
            path
        } else {
            self.directory.join(path)
        };
        if remember && path != self.directory {
            self.history.truncate(self.cursor + 1);
            self.history.push(path.clone());
            self.cursor = self.history.len() - 1;
        }
        self.clear_preview();
        self.selected = None;
        self.entries.clear();
        self.filter.clear();
        self.listing_error = None;
        self.truncated = false;
        self.generation += 1;
        self.directory = path;
        self.address = self.directory.display().to_string();
        self.started = true;
        self.loading = true;
        self.send(Request::List(
            self.generation,
            self.directory.clone(),
            self.hidden,
        ));
    }
    fn select(&mut self, entry: Entry) {
        if self.selected.as_ref().is_some_and(|s| s.path == entry.path) && self.preview.is_some() {
            self.stop_audio();
            self.autoplay = Some(self.generation);
            return;
        }
        self.clear_preview();
        self.generation += 1;
        if !entry.directory {
            self.preview_loading = true;
            self.autoplay = Some(self.generation);
            self.send(Request::Preview(self.generation, entry.path.clone()));
        }
        self.selected = Some(entry);
    }
    pub(super) fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(reply) = self.replies.try_recv() {
            match reply {
                Reply::List(id, result) if id == self.generation => {
                    self.loading = false;
                    match result {
                        Ok(list) => {
                            self.entries = list.entries;
                            self.truncated = list.truncated;
                        }
                        Err(e) => self.listing_error = Some(e),
                    }
                }
                Reply::Preview(id, result) if id == self.generation => {
                    self.preview_loading = false;
                    match result {
                        Ok(asset) => {
                            if let Some(data) = &asset.prepared {
                                if let Content::Image {
                                    rgba,
                                    width,
                                    height,
                                } = &data.content
                                {
                                    self.texture = Some(ctx.load_texture(
                                        "library-preview",
                                        egui::ColorImage::from_rgba_unmultiplied(
                                            [*width as usize, *height as usize],
                                            rgba,
                                        ),
                                        egui::TextureOptions::LINEAR,
                                    ));
                                }
                            }
                            self.preview = Some(asset);
                        }
                        Err(e) => self.preview_error = Some(e),
                    }
                }
                _ => {}
            }
        }
        if let Some(job) = self.pending.take() {
            self.send(job);
        }
        if self
            .audio_started
            .is_some_and(|t| t.elapsed().as_secs_f64() > self.preview_duration + 0.1)
        {
            self.stop_audio();
        }
        if self.loading || self.preview_loading || self.audio.is_some() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }
    fn take_autoplay(&mut self) -> bool {
        if self.preview_loading {
            return false;
        }
        self.autoplay.take() == Some(self.generation)
            && self
                .preview
                .as_ref()
                .and_then(|a| a.prepared.as_ref())
                .is_some_and(|p| matches!(p.content, Content::Audio { .. }))
    }
    /// `output` is the chosen device and listening gain.
    fn audition(&mut self, output: (Option<&str>, f32)) -> Result<(), String> {
        if self.audio.is_some() {
            self.stop_audio();
            return Ok(());
        }
        let asset = self.preview.as_ref().ok_or("No audio preview loaded")?;
        let Some(Content::Audio { samples, rate }) = asset.prepared.as_ref().map(|p| &p.content)
        else {
            return Err("Select an audio file to listen".into());
        };
        self.preview_duration = samples.len() as f64 / *rate as f64;
        let mut project = Project::empty();
        let source = project.add(
            Drawing::Rectangle {
                position: [0.; 2],
                size: [100.; 2],
                text: "AUDIO FILE\nLOOP 0".into(),
            },
            INK,
        );
        project.element_mut(source).unwrap().asset = Some(asset.clone());
        let out = project.add(
            Drawing::Rectangle {
                position: [200., 0.],
                size: [100.; 2],
                text: "OUT".into(),
            },
            INK,
        );
        project.add(
            Drawing::Arrow {
                from: Endpoint {
                    position: [0.; 2],
                    attached: Some(source),
                    output: Output::Main,
                    parameter: None,
                },
                to: Endpoint {
                    position: [0.; 2],
                    attached: Some(out),
                    output: Output::Main,
                    parameter: None,
                },
            },
            INK,
        );
        let audio = Audio::open_on(output.0)?;
        audio.set_volume(output.1);
        audio.update(&Graph::from_project(&project));
        audio.play(true);
        self.audio = Some(audio);
        self.audio_started = Some(Instant::now());
        Ok(())
    }
}
fn size_label(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024. * 1024.))
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.)
    } else {
        format!("{bytes} B")
    }
}
impl Editor {
    pub(super) fn library_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let width = ui.available_width();
        egui::Frame::new()
            .fill(BG)
            .corner_radius(8)
            .inner_margin(2)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for (examples, label) in [(false, "Files"), (true, "Examples")] {
                        let on = self.library.examples == examples;
                        let text = egui::RichText::new(label).size(12.5).color(if on {
                            color(INK)
                        } else {
                            MUTED
                        });
                        let button = egui::Button::new(text)
                            .fill(if on { PANEL } else { Color32::TRANSPARENT })
                            .stroke(Stroke::NONE)
                            .corner_radius(6)
                            .min_size(Vec2::new((width - 6.0) / 2.0, 26.0));
                        if ui.add(button).clicked() {
                            self.library.examples = examples;
                        }
                    }
                });
            });
        ui.add_space(8.0);
        if self.library.examples {
            self.library.stop_audio();
            self.recipes_ui(ui);
            return;
        }
        if !self.library.started {
            self.library.navigate(self.library.directory.clone(), false);
        }
        self.library.poll(ctx);
        if self.library.take_autoplay() {
            if let Err(error) = self
                .library
                .audition((self.settings.output_device.as_deref(), self.settings.gain()))
            {
                self.library.preview_error = Some(error);
            }
        }
        let mut navigate = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let back = self.library.cursor > 0;
            let forward = self.library.cursor + 1 < self.library.history.len();
            let parent = self.library.directory.parent().map(|p| p.to_owned());
            let step = |ui: &mut egui::Ui, on: bool, icon: Icon, label: &str| {
                ui.add_enabled_ui(on, |ui| icon_button(ui, icon, label, false).clicked())
                    .inner
            };
            if step(ui, back, Icon::Back, "Back") {
                self.library.cursor -= 1;
                navigate = Some((self.library.history[self.library.cursor].clone(), false));
            }
            if step(ui, forward, Icon::Forward, "Forward") {
                self.library.cursor += 1;
                navigate = Some((self.library.history[self.library.cursor].clone(), false));
            }
            if step(ui, parent.is_some(), Icon::Up, "Parent folder") {
                navigate = parent.map(|p| (p, true));
            }
            let here = self.library.directory.file_name();
            let here = here.map_or("Computer".into(), |n| n.to_string_lossy());
            ui.add_space(6.0);
            let width = (ui.available_width() - 34.0).max(30.0);
            ui.allocate_ui_with_layout(
                Vec2::new(width, 28.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_min_width(width);
                    ui.add(egui::Label::new(egui::RichText::new(here).size(13.0)).truncate())
                        .on_hover_text(self.library.directory.display().to_string());
                },
            );
            let more = icon_button(ui, Icon::More, "Folder options", false);
            let popup = ui.make_persistent_id("library-more");
            if more.clicked() {
                ui.memory_mut(|m| m.toggle_popup(popup));
            }
            let mut open = None;
            let mut choose = false;
            egui::popup_below_widget(
                ui,
                popup,
                &more,
                egui::PopupCloseBehavior::CloseOnClickOutside,
                |ui| {
                    ui.set_min_width(200.0);
                    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
                        for (name, path) in [
                            ("Home", home.clone()),
                            ("Desktop", home.join("Desktop")),
                            ("Downloads", home.join("Downloads")),
                            ("Documents", home.join("Documents")),
                            ("Music", home.join("Music")),
                            ("Volumes", PathBuf::from("/Volumes")),
                            ("Computer", PathBuf::from("/")),
                        ] {
                            if Row::new(name).show(ui, ("place", name)).clicked() {
                                open = Some((path, true));
                            }
                        }
                    }
                    ui.separator();
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut self.library.address)
                            .desired_width(f32::INFINITY)
                            .hint_text("Folder path"),
                    );
                    if (field.has_focus() || field.lost_focus())
                        && ctx.input(|i| i.key_pressed(Key::Enter))
                    {
                        let text = self.library.address.trim();
                        let path = if text == "~" || text.starts_with("~/") {
                            let home = std::env::var_os("HOME")
                                .map(PathBuf::from)
                                .unwrap_or_else(|| PathBuf::from("/"));
                            home.join(text.trim_start_matches('~').trim_start_matches('/'))
                        } else {
                            PathBuf::from(text)
                        };
                        open = Some((path, true));
                    }
                    choose = Row::new("Choose folder…")
                        .show(ui, "place-choose")
                        .clicked();
                    if Row::new("Refresh").show(ui, "place-refresh").clicked() {
                        open = Some((self.library.directory.clone(), false));
                    }
                    if ui
                        .checkbox(&mut self.library.hidden, "Show hidden files")
                        .changed()
                    {
                        open = Some((self.library.directory.clone(), false));
                    }
                    if choose || open.is_some() {
                        ui.memory_mut(|m| m.close_popup());
                    }
                },
            );
            if choose {
                if let Some(p) = rfd::FileDialog::new()
                    .set_directory(&self.library.directory)
                    .pick_folder()
                {
                    open = Some((p, true));
                }
            }
            navigate = open.or(navigate.take());
        });
        ui.add_space(4.0);
        search_field(ui, &mut self.library.filter, "Search this folder");
        ui.add_space(6.0);
        if let Some((path, remember)) = navigate.take() {
            self.library.navigate(path, remember);
        }
        let available = ui.available_height();
        let list_height = (available - 170.0).max(80.0);
        let query = self.library.filter.to_lowercase();
        let rows: Vec<usize> = self
            .library
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.name.to_lowercase().contains(&query))
            .map(|(i, _)| i)
            .collect();
        let mut selected = None;
        egui::ScrollArea::vertical()
            .id_salt("library-files")
            .max_height(list_height)
            .min_scrolled_height(60.)
            .auto_shrink([false, false])
            .show_rows(ui, ROW, rows.len(), |ui, range| {
                for i in range {
                    let e = &self.library.entries[rows[i]];
                    let chosen = self
                        .library
                        .selected
                        .as_ref()
                        .is_some_and(|s| s.path == e.path);
                    let response = Row {
                        icon: Some(if e.directory {
                            Icon::Folder
                        } else {
                            Icon::File
                        }),
                        selected: chosen,
                        drag: true,
                        ..Row::new(&e.name)
                    }
                    .show(ui, ("file", &e.path));
                    if !e.directory {
                        response.dnd_set_drag_payload(FileDrag(e.path.clone()));
                    }
                    if response.double_clicked() && e.directory {
                        navigate = Some((e.path.clone(), true));
                    } else if response.clicked() {
                        selected = Some(e.clone());
                    }
                    response.on_hover_text(format!(
                        "{}\n{}",
                        e.path.display(),
                        if e.directory {
                            "Double-click to open folder".into()
                        } else {
                            format!("{} · drag onto the canvas", size_label(e.bytes))
                        }
                    ));
                }
            });
        if let Some((path, remember)) = navigate {
            self.library.navigate(path, remember);
        } else if let Some(entry) = selected {
            self.library.select(entry);
            ctx.request_repaint();
        }
        if self.library.loading {
            ui.label("Reading folder…");
        } else if let Some(error) = &self.library.listing_error {
            ui.colored_label(Color32::LIGHT_RED, error);
        } else if rows.is_empty() {
            ui.label(if self.library.filter.is_empty() {
                "This folder is empty."
            } else {
                "No files match this filter."
            });
        }
        if self.library.truncated {
            ui.label("Showing the first 10,000 entries. Open a smaller folder.");
        }
        ui.separator();
        heading(ui, "Preview");
        inset(ui, |ui| self.preview_ui(ui, ctx));
    }
    fn preview_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(entry) = self.library.selected.clone() else {
            ui.label("Select a file to preview it. Drag a file onto the canvas to import it.");
            return;
        };
        ui.label(egui::RichText::new(&entry.name).strong());
        ui.label(
            egui::RichText::new(if entry.directory {
                "Folder".into()
            } else {
                size_label(entry.bytes)
            })
            .size(11.)
            .color(MUTED),
        );
        if entry.directory {
            if ui.button("Open folder").clicked() {
                self.library.navigate(entry.path, true);
            }
            return;
        }
        ui.horizontal(|ui| {
            if ui
                .add_enabled(entry.regular, egui::Button::new("Add to canvas"))
                .clicked()
            {
                self.queue_import(entry.path.clone(), self.world(self.canvas.center()), ctx);
            }
            if cfg!(target_os = "macos")
                && ui
                    .button("Quick Look")
                    .on_hover_text("Open the macOS preview for this file")
                    .clicked()
            {
                let path = entry.path.clone();
                std::thread::spawn(move || {
                    let _ = std::process::Command::new("/usr/bin/qlmanage")
                        .arg("-p")
                        .arg(path)
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .status();
                });
            }
        });
        if self.library.preview_loading {
            ui.label("Preparing preview…");
            return;
        }
        if let Some(error) = &self.library.preview_error {
            ui.colored_label(Color32::LIGHT_RED, error);
            return;
        }
        let prepared = self
            .library
            .preview
            .as_ref()
            .and_then(|a| a.prepared.clone());
        if let Some(data) = prepared {
            if let Some(notice) = &data.notice {
                ui.label(egui::RichText::new(notice).size(10.).color(MUTED));
            }
            match &data.content {
                Content::Image { width, height, .. } => {
                    ui.label(format!("{width} × {height}"));
                    if let Some(texture) = &self.library.texture {
                        ui.add(
                            egui::Image::new(texture)
                                .max_size(Vec2::new(
                                    ui.available_width(),
                                    ui.available_height().max(40.),
                                ))
                                .maintain_aspect_ratio(true),
                        );
                    }
                }
                Content::Audio { samples, rate } => {
                    let seconds = samples.len() as f64 / *rate as f64;
                    ui.label(format!(
                        "{}:{:02} · {:.0} Hz",
                        seconds as u64 / 60,
                        seconds as u64 % 60,
                        rate
                    ));
                    if ui
                        .button(if self.library.audio.is_some() {
                            "■ Stop preview"
                        } else {
                            "▶ Listen"
                        })
                        .clicked()
                    {
                        if let Err(error) = self.library.audition((
                            self.settings.output_device.as_deref(),
                            self.settings.gain(),
                        )) {
                            self.library.preview_error = Some(error);
                        }
                    }
                    let (r, _) = ui
                        .allocate_exact_size(Vec2::new(ui.available_width(), 70.), Sense::hover());
                    ui.painter().rect_filled(r, 4., BG);
                    for (i, peak) in data.waveform.iter().enumerate() {
                        let x = r.left() + r.width() * i as f32 / data.waveform.len().max(1) as f32;
                        ui.painter().line_segment(
                            [
                                Pos2::new(x, r.center().y - peak[0] * r.height() * 0.45),
                                Pos2::new(x, r.center().y - peak[1] * r.height() * 0.45),
                            ],
                            Stroke::new(1., color(MINT)),
                        );
                    }
                    if let Some(start) = self.library.audio_started {
                        let x = r.left()
                            + r.width()
                                * (start.elapsed().as_secs_f64() / seconds.max(0.001)).min(1.)
                                    as f32;
                        ui.painter().line_segment(
                            [Pos2::new(x, r.top()), Pos2::new(x, r.bottom())],
                            Stroke::new(1., color(PARAMETER)),
                        );
                    }
                }
                Content::Text { text, .. } => {
                    egui::ScrollArea::vertical()
                        .id_salt("library-text")
                        .max_height(ui.available_height().max(50.))
                        .show(ui, |ui| {
                            ui.label(text.chars().take(8000).collect::<String>());
                        });
                }
                Content::Bytes(bytes) => {
                    ui.label("Raw data · use Quick Look for a system preview.");
                    ui.monospace(
                        bytes
                            .iter()
                            .take(64)
                            .map(|b| format!("{b:02X} "))
                            .collect::<String>(),
                    );
                }
            }
        }
    }
    pub(super) fn library_drop(&mut self, response: &egui::Response, ctx: &egui::Context) {
        if let Some(file) = response.dnd_hover_payload::<FileDrag>() {
            if let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) {
                let painter = ctx.layer_painter(egui::LayerId::new(
                    egui::Order::Tooltip,
                    "library-drag".into(),
                ));
                painter.text(
                    pos + Vec2::new(16., 18.),
                    Align2::LEFT_TOP,
                    format!(
                        "+ {}",
                        file.0.file_name().unwrap_or_default().to_string_lossy()
                    ),
                    FontId::proportional(13.),
                    color(MINT),
                );
            }
        }
        // Taking a payload of the wrong type would still consume it.
        let recipe = egui::DragAndDrop::has_payload_of_type::<RecipeDrag>(ctx)
            .then(|| response.dnd_release_payload::<RecipeDrag>())
            .flatten();
        if let Some(recipe) = recipe {
            let point = ctx.input(|i| i.pointer.interact_pos());
            let point = point.map(|p| self.world(p));
            self.gesture = None;
            self.press_origin = None;
            self.insert_recipe(recipe.0, point);
        }
        if let Some(file) = response.dnd_release_payload::<FileDrag>() {
            let point = self.world(
                ctx.input(|i| i.pointer.interact_pos())
                    .unwrap_or(self.canvas.center()),
            );
            self.gesture = None;
            self.press_origin = None;
            self.queue_import(file.0.clone(), point, ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            static ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let p = std::env::temp_dir().join(format!(
                "squigs-library-test-{}-{}",
                std::process::id(),
                ID.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir_all(p.join("Folder")).unwrap();
            std::fs::write(p.join("note.txt"), "A local text preview.\nSecond line.").unwrap();
            std::fs::write(p.join(".hidden"), "Hidden").unwrap();
            Self(p)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn wait(library: &mut Library, ctx: &egui::Context) {
        let end = Instant::now() + Duration::from_secs(4);
        while library.loading || library.preview_loading {
            library.poll(ctx);
            assert!(Instant::now() < end, "Browser worker timed out");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    #[test]
    fn directory_navigation_lists_real_files_and_handles_missing_paths() {
        let f = Fixture::new();
        let list = list_directory(&f.0, false).unwrap();
        assert_eq!(list.entries.len(), 2);
        assert!(list.entries[0].directory);
        assert_eq!(list.entries[1].name, "note.txt");
        assert!(list.entries[1].regular);
        assert_eq!(list_directory(&f.0, true).unwrap().entries.len(), 3);
        assert!(list_directory(&f.0.join("missing"), false).is_err());
        assert!(Asset::read(&f.0).is_err());
        let ctx = egui::Context::default();
        let mut library = Library::default();
        library.navigate(f.0.clone(), true);
        wait(&mut library, &ctx);
        library.navigate(f.0.join("Folder"), true);
        wait(&mut library, &ctx);
        assert!(library.entries.is_empty());
        library.cursor -= 1;
        library.navigate(library.history[library.cursor].clone(), false);
        wait(&mut library, &ctx);
        assert_eq!(library.entries.len(), 2);
        library.navigate(f.0.join("missing"), true);
        wait(&mut library, &ctx);
        assert!(library.listing_error.is_some());
    }
    #[test]
    fn preview_worker_decodes_text_image_audio_and_ignores_stale_selection() {
        let f = Fixture::new();
        let ctx = egui::Context::default();
        let mut library = Library::default();
        image::RgbaImage::from_pixel(4, 3, image::Rgba([10, 20, 30, 255]))
            .save(f.0.join("image.png"))
            .unwrap();
        let mut wav = hound::WavWriter::create(
            f.0.join("tone.wav"),
            hound::WavSpec {
                channels: 1,
                sample_rate: 8000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .unwrap();
        for i in 0..800 {
            wav.write_sample(((i as f32 * 0.1).sin() * 8000.) as i16)
                .unwrap();
        }
        wav.finalize().unwrap();
        library.navigate(f.0.clone(), true);
        wait(&mut library, &ctx);
        let entry = |name: &str| {
            list_directory(&f.0, false)
                .unwrap()
                .entries
                .into_iter()
                .find(|e| e.name == name)
                .unwrap()
        };
        library.select(entry("note.txt"));
        wait(&mut library, &ctx);
        assert!(library
            .preview
            .as_ref()
            .unwrap()
            .prepared
            .as_ref()
            .unwrap()
            .text()
            .unwrap()
            .contains("Second line"));
        library.select(entry("image.png"));
        wait(&mut library, &ctx);
        assert!(library.texture.is_some());
        library.select(entry("note.txt"));
        library.select(entry("tone.wav"));
        wait(&mut library, &ctx);
        assert!(library.texture.is_none());
        assert!(
            matches!(&library.preview.as_ref().unwrap().prepared.as_ref().unwrap().content,Content::Audio{samples,rate} if samples.len()==800 && *rate==8000.)
        );
        assert!(
            library.take_autoplay(),
            "Clicking audio requests playback as soon as decoded"
        );
        assert!(!library.take_autoplay(), "A preview only starts once");
        library.select(entry("tone.wav"));
        assert!(
            !library.preview_loading,
            "Repeated clicks reuse the decoded sample"
        );
        assert!(
            library.take_autoplay(),
            "Clicking the same sound replays it"
        );
        library.select(entry("note.txt"));
        wait(&mut library, &ctx);
        assert!(!library.take_autoplay(), "Text never starts audio");
        library.select(entry("tone.wav"));
        library.stop_audio(); // Closing the sidebar while the worker is loading.
        wait(&mut library, &ctx);
        assert!(
            !library.take_autoplay(),
            "A late decode cannot restart a hidden preview"
        );
        library.select(entry("tone.wav"));
        library.select(entry("note.txt"));
        wait(&mut library, &ctx);
        assert!(
            !library.take_autoplay(),
            "Stale audio cannot replace a newer selection"
        );
    }
    fn frame(e: &mut Editor, events: Vec<egui::Event>) {
        let ctx = e.context.clone();
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280., 860.))),
                events,
                ..Default::default()
            },
            |ctx| {
                e.titlebar(ctx);
                e.sidebar_ui(ctx);
                e.canvas_ui(ctx);
            },
        );
    }
    #[test]
    fn browser_drop_imports_at_canvas_location_and_supports_undo() {
        let f = Fixture::new();
        let mut e = Editor::create(egui::Context::default());
        e.project = Project::empty();
        e.graph = Graph::default();
        e.fitted = true;
        e.pan = Vec2::ZERO;
        e.sidebar = Some(SidebarTab::Library);
        e.library.navigate(f.0.clone(), true);
        let ctx = e.context.clone();
        wait(&mut e.library, &ctx);
        frame(&mut e, vec![]);
        let pos = Pos2::new(700., 400.);
        frame(&mut e, vec![egui::Event::PointerMoved(pos)]);
        let world = e.world(pos);
        egui::DragAndDrop::set_payload(&ctx, FileDrag(f.0.join("note.txt")));
        frame(
            &mut e,
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert_eq!(e.imports_pending, 1);
        let end = Instant::now() + Duration::from_secs(4);
        while e.imports_pending > 0 {
            e.poll_media(&ctx);
            assert!(Instant::now() < end);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(e.project.elements.len(), 1);
        let element = &e.project.elements[0];
        assert!(matches!(element.drawing,Drawing::Rectangle{position,..} if position==world));
        assert!(element.asset.is_some());
        e.undo();
        assert!(e.project.elements.is_empty());
        assert!(f.0.join("note.txt").exists());
    }
}

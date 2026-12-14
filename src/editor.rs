mod autosave;
mod controls;
mod frames;
mod ink;
mod instruments;
mod lesson;
mod library;
mod meter;
mod midi;
mod own;
mod resonator;
mod settings;
mod side;
mod signals;
use crate::open_files;
use eframe::egui::{
    self, Align2, Color32, FontFamily, FontId, Key, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};
use side::{
    heading, help_beside, icon_button, icon_button_at, inset, plain_name, search_field, section,
    Icon, Row, ROW,
};
use squigs::{
    audio::Audio,
    catalog::{self, module_size},
    graph::Graph,
    model::{
        Drawing, Element, Endpoint, Id, Mapping, Point, Project, Timing, CONTROL, INK, LILAC, MINT,
        PARAMETER,
    },
    parser::{self, Kind, Output, Param, Wave},
    project::{self, History},
    recording::Recording,
};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::atomic::Ordering,
};

const BG: Color32 = Color32::from_rgb(17, 17, 18);
const PANEL: Color32 = Color32::from_rgb(32, 33, 41);
const MUTED: Color32 = Color32::from_rgb(133, 138, 157);
const ACCENT: Color32 = Color32::from_rgb(185, 172, 242);
const CHROME: Color32 = Color32::from_rgb(23, 26, 29);
const BORDER: Color32 = Color32::from_rgb(43, 47, 52);
const TITLEBAR_HEIGHT: f32 = 38.0;

#[derive(Clone, Copy, PartialEq)]
enum SidebarTab {
    Modules,
    Library,
    Projects,
    Settings,
}

impl SidebarTab {
    fn label(self) -> &'static str {
        match self {
            Self::Modules => "Modules",
            Self::Library => "Library",
            Self::Projects => "Projects",
            Self::Settings => "Settings",
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Select,
    Hand,
    Rectangle,
    Arrow,
    Text,
    Pencil,
    Line,
    Frame,
}
impl Tool {
    fn hint(self) -> &'static str {
        match self {
            Self::Select => "Drag to move · double-click to edit · Shift to select more",
            Self::Hand => "Drag to explore · scroll to pan · ⌘/Ctrl + scroll to zoom",
            Self::Rectangle => "Draw a box, then give it a name. Try OSC, LPF, or OUT.",
            Self::Arrow => "Drag a module output to a body input or a blue parameter box",
            Self::Text => "Click a box to name it, or click anywhere to leave a note",
            Self::Pencil => "Sketch freely. Some ideas don’t need to make a sound.",
            Self::Line => "Drag to draw a line · just a line, just an idea",
            Self::Frame => {
                "Drag around boxes to keep them together · C closes a frame into one box"
            }
        }
    }
}

enum Gesture {
    Resonator {
        id: Id,
        index: usize,
        origin: Pos2,
        original: squigs::resonator::Mode,
        decay: bool,
        before: Project,
    },
    Keys,
    Roll {
        id: Id,
        index: usize,
        mode: u8,
        origin: Pos2,
        original: squigs::instruments::Note,
        before: Project,
    },
    Visual {
        id: Id,
        parameter: Param,
        before: Project,
    },
    ParameterMove {
        id: Id,
        parameter: Param,
        start: Point,
        before: Project,
    },
    Parameter {
        id: Id,
        parameter: Param,
        previous: Pos2,
        value: f32,
        before: Project,
    },
    Pattern {
        id: Id,
        fill: Option<bool>,
        previous: Pos2,
        before: Project,
    },
    Rewire {
        id: Id,
        source: bool,
        before: Project,
    },
    Move {
        start: Point,
        before: Project,
    },
    Bend {
        id: Id,
        start: Point,
        before: Project,
    },
    Resize {
        id: Id,
        start: Point,
        before: Project,
    },
    Draw {
        start: Point,
        current: Point,
        points: Vec<Point>,
        from: Option<(Id, Output)>,
    },
    Marquee {
        start: Point,
        current: Point,
        additive: bool,
    },
    Pan {
        start: Pos2,
        pan: Vec2,
    },
}

/// A recipe being dragged from the Library.
struct RecipeDrag(&'static str);

enum InlineTarget {
    Parameter(Param),
    Step(usize),
}
struct InlineEdit {
    id: Id,
    target: InlineTarget,
    text: String,
    before: Project,
    focus: bool,
}

pub struct Editor {
    library: library::Library,
    media_worker: squigs::speech::Worker,
    imports_pending: usize,
    pending_speech: HashSet<u64>,
    speech_cache: HashMap<u64, Result<std::sync::Arc<squigs::media::Prepared>, String>>,
    media_textures: HashMap<u64, egui::TextureHandle>,
    live_previews: HashMap<Id, (squigs::live_media::Frame, Option<egui::TextureHandle>)>,
    parameter_menu: Option<Id>,
    keyboard_keys: Vec<Key>,
    context: egui::Context,
    project: Project,
    saved: Project,
    path: Option<PathBuf>,
    history: History,
    graph: Graph,
    audio: Option<Audio>,
    audio_error: Option<String>,
    /// Dropouts seen so far, and when the last one happened.
    dropouts: (usize, f64),
    /// Output device names, refreshed when the choice is opened.
    devices: Vec<String>,
    playing: bool,
    /// The step of the lesson that is on.
    lesson: Option<usize>,
    recording: Option<Recording>,
    recording_started: f64,
    /// When Play was last pressed, for the time in the title bar.
    play_started: f64,
    gate_latch: bool,
    selection: HashSet<Id>,
    clipboard: Option<Project>,
    tool: Tool,
    color: [u8; 3],
    zoom: f32,
    pan: Vec2,
    canvas: Rect,
    fitted: bool,
    gesture: Option<Gesture>,
    press_origin: Option<Pos2>,
    inspector: Option<Id>,
    canvas_label: bool,
    parameter_focus: Option<Param>,
    inline_edit: Option<InlineEdit>,
    edit_before: Option<Project>,
    focus_text: bool,
    grid: bool,
    help: bool,
    /// The About sheet (Squigs, its version and the SpaceKidLabs lockup).
    about: bool,
    sidebar: Option<SidebarTab>,
    last_sidebar: SidebarTab,
    open_groups: HashSet<&'static str>,
    /// The group opened last, named at the top of the menu while it stays open.
    current_group: Option<&'static str>,
    example_query: String,
    logo: egui::TextureHandle,
    app_icon: egui::TextureHandle,
    lockup: egui::TextureHandle,
    window_title: String,
    module_query: String,
    reference_tab: usize,
    message: String,
    message_time: f64,
    confirm: Option<PendingAction>,
    /// A sketch file dropped on the window, opened once the unsaved-changes prompt is answered.
    dropped_sketch: Option<PathBuf>,
    skipped_sketches: usize,
    autosave: Option<autosave::Autosave>,
    recovered: Vec<autosave::Recovered>,
    /// The file recovered work came from; only a suggestion for where to save it.
    recovered_from: Option<PathBuf>,
    settings: settings::Settings,
    signals: signals::Signals,
    midi: midi::Shared,
    /// Only in the real app.
    midi_devices: Option<midi::Devices>,
    /// The control that takes the next knob that moves.
    midi_learn: Option<Id>,
    knob_moved: Option<std::time::Instant>,
    /// Only set in the real app; tests never touch the user's settings.
    settings_path: Option<PathBuf>,
    /// Your own modules; also only in the real app.
    modules_dir: Option<PathBuf>,
    own_modules: Vec<String>,
}

#[derive(Clone, Copy)]
enum PendingAction {
    New,
    Lesson,
    Open,
    OpenDropped,
    Example,
    Planning,
    Sequencing,
    Media,
    Instruments,
    Samples,
    Resonators,
    LiveMedia,
    /// One of `boards::BOARDS`.
    Board(usize),
    Close,
}

impl Editor {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        {
            let mut editor = Self::create(cc.egui_ctx.clone());
            editor.start_settings();
            editor.start_modules();
            editor.open_audio(editor.settings.output_device.clone());
            editor.restore_session();
            editor.start_autosave();
            editor.greet();
            editor.start_midi();
            editor
        }
    }

    pub fn open_initial(&mut self, path: &std::path::Path) -> Result<(), String> {
        self.project = project::load(path)?;
        self.saved = self.project.clone();
        self.lesson = None;
        self.path = Some(path.to_owned());
        self.remember_sketch(path);
        self.selection.clear();
        self.fitted = false;
        self.sync_graph();
        Ok(())
    }

    fn create(ctx: egui::Context) -> Self {
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert(
            "Caveat".into(),
            egui::FontData::from_static(include_bytes!("../assets/Caveat.ttf")).into(),
        );
        fonts
            .families
            .insert(FontFamily::Name("sketch".into()), vec!["Caveat".into()]);
        // Inter for the interface; egui's own fonts stay behind it for symbols it lacks.
        fonts.font_data.insert(
            "Inter".into(),
            egui::FontData::from_static(include_bytes!("../assets/Inter-Medium.ttf")).into(),
        );
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "Inter".into());
        ctx.set_fonts(fonts);
        let mut style = (*ctx.style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = BG;
        style.visuals.window_fill = PANEL;
        style.visuals.extreme_bg_color = Color32::from_rgb(25, 26, 33);
        style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(43, 44, 55);
        style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(56, 55, 73);
        style.visuals.widgets.active.bg_fill = Color32::from_rgb(73, 65, 101);
        style.visuals.selection.bg_fill = Color32::from_rgb(78, 66, 110);
        style.visuals.selection.stroke = Stroke::new(1.0, ACCENT);
        style.visuals.window_corner_radius = 14.into();
        style.visuals.window_stroke = Stroke::new(1.0, Color32::from_rgb(48, 51, 62));
        for widget in [
            &mut style.visuals.widgets.inactive,
            &mut style.visuals.widgets.hovered,
            &mut style.visuals.widgets.active,
            &mut style.visuals.widgets.noninteractive,
        ] {
            widget.corner_radius = 8.into();
        }
        style.animation_time = 0.15;
        style.spacing.item_spacing = Vec2::new(10.0, 8.0);
        style.spacing.button_padding = Vec2::new(9.0, 6.0);
        style.spacing.interact_size.y = 30.0;
        style.visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(36, 39, 46);
        style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
        style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT.gamma_multiply(0.6));
        ctx.set_style(style);
        let icon =
            eframe::icon_data::from_png_bytes(include_bytes!("../assets/Squigs-titlebar.png"))
                .expect("bundled title bar icon");
        let app_icon = png_texture(&ctx, "app-icon", include_bytes!("../assets/Squigs.png"));
        let lockup = png_texture(
            &ctx,
            "lockup",
            include_bytes!("../assets/SpaceKidLabs-lockup.png"),
        );
        let logo = ctx.load_texture(
            "Squigs",
            egui::ColorImage::from_rgba_unmultiplied(
                [icon.width as usize, icon.height as usize],
                &icon.rgba,
            ),
            egui::TextureOptions::LINEAR,
        );
        let project = Project::sequencing_board();
        let graph = Graph::from_project(&project);

        Self {
            media_worker: squigs::speech::Worker::default(),
            imports_pending: 0,
            pending_speech: HashSet::new(),
            speech_cache: HashMap::new(),
            media_textures: HashMap::new(),
            live_previews: HashMap::new(),
            parameter_menu: None,
            keyboard_keys: vec![],
            library: library::Library::default(),
            context: ctx,
            saved: project.clone(),
            project,
            path: None,
            history: History::default(),
            graph,
            audio: None,
            audio_error: None,
            dropouts: (0, f64::NEG_INFINITY),
            devices: vec![],
            playing: false,
            lesson: None,
            recording: None,
            recording_started: 0.0,
            play_started: 0.0,
            gate_latch: false,
            selection: HashSet::new(),
            clipboard: None,
            tool: Tool::Select,
            color: INK,
            zoom: 1.0,
            pan: Vec2::ZERO,
            canvas: Rect::NOTHING,
            fitted: false,
            gesture: None,
            press_origin: None,
            inspector: None,
            canvas_label: false,
            parameter_focus: None,
            inline_edit: None,
            edit_before: None,
            focus_text: false,
            grid: false,
            help: false,
            about: false,
            sidebar: Some(SidebarTab::Modules),
            last_sidebar: SidebarTab::Modules,
            open_groups: HashSet::from(["Yours", catalog::CATEGORIES[0], "Boards", "Recipes"]),
            current_group: Some(catalog::CATEGORIES[0]),
            example_query: String::new(),
            logo,
            app_icon,
            lockup,
            window_title: String::new(),
            module_query: String::new(),
            reference_tab: 0,
            message: String::new(),
            message_time: 0.0,
            confirm: None,
            dropped_sketch: None,
            skipped_sketches: 0,
            autosave: None,
            recovered: vec![],
            recovered_from: None,
            settings: Default::default(),
            signals: Default::default(),
            midi: Default::default(),
            midi_devices: None,
            midi_learn: None,
            knob_moved: None,
            settings_path: None,
            modules_dir: None,
            own_modules: vec![],
        }
    }

    fn screen(&self, p: Point) -> Pos2 {
        self.canvas.min + self.pan + Vec2::new(p[0], p[1]) * self.zoom
    }
    fn world(&self, p: Pos2) -> Point {
        let p = (p - self.canvas.min - self.pan) / self.zoom;
        [p.x, p.y]
    }
    fn dirty(&self) -> bool {
        self.project != self.saved
    }
    fn notify(&mut self, ctx: &egui::Context, text: impl Into<String>) {
        self.message = text.into();
        self.message_time = ctx.input(|i| i.time);
    }
    fn commit_edit(&mut self) {
        if let Some(Element {
            drawing: Drawing::Rectangle { text, size, .. },
            group: None,
            ..
        }) = self.inspector.and_then(|id| self.project.element_mut(id))
        {
            if let Some(m) = parser::parse(text) {
                if matches!(
                    m.kind,
                    Kind::Steps
                        | Kind::Curve
                        | Kind::Modal
                        | Kind::Scope
                        | Kind::Adsr
                        | Kind::Mix
                        | Kind::Keyboard
                        | Kind::PianoRoll
                        | Kind::Pan
                ) {
                    let wanted = module_size(m.kind);
                    size[0] = size[0].max(wanted[0]);
                    size[1] = size[1].max(wanted[1]);
                }
            }
        }
        if let Some(id) = self.inspector {
            self.bring_in_module(id);
        }
        if let Some(before) = self.edit_before.take() {
            self.history.record(before, &self.project);
        }
    }
    fn close_inspector(&mut self) {
        self.commit_edit();
        self.inspector = None;
        self.canvas_label = false;
    }
    fn inspect(&mut self, id: Id) {
        self.parameter_focus = None;
        if self.inspector == Some(id) {
            return;
        }
        self.close_inspector();
        self.edit_before = Some(self.project.clone());
        self.inspector = Some(id);
        self.focus_text = true;
        self.selection.clear();
        self.selection.insert(id);
    }
    fn edit_label(&mut self, id: Id) {
        self.inspect(id);
        self.canvas_label = self
            .project
            .element(id)
            .is_some_and(|e| matches!(e.drawing, Drawing::Rectangle { .. } | Drawing::Text { .. }));
    }
    fn poll_media(&mut self, ctx: &egui::Context) {
        while let Ok(reply) = self.media_worker.replies.try_recv() {
            match reply {
                squigs::speech::Reply::Imported(result, point, target) => {
                    self.imports_pending = self.imports_pending.saturating_sub(1);
                    match result {
                        Ok(asset) => self.add_asset_to(asset, point, target, ctx),
                        Err(error) => self.notify(ctx, format!("Import: {error}")),
                    }
                }
                squigs::speech::Reply::Spoken(key, result) => {
                    self.pending_speech.remove(&key);
                    if let Err(error) = &result {
                        self.notify(ctx, format!("Speech: {error}"));
                    }

                    self.speech_cache.insert(key, result);
                }
            }
        }
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        let point = self.world(
            ctx.input(|i| i.pointer.hover_pos())
                .filter(|p| self.canvas.contains(*p))
                .unwrap_or(self.canvas.center()),
        );
        let mut sketches = open_files::take(ctx);
        for (i, file) in dropped.into_iter().enumerate() {
            let point = [point[0] + i as f32 * 28.0, point[1] + i as f32 * 28.0];
            if let Some(path) = file.path {
                if project::is_sketch(&path) {
                    // A dropped sketch opens (after the unsaved-changes prompt) instead of
                    // being imported as media.
                    sketches.push(path);
                    continue;
                }
                self.queue_import(path, point, ctx);
            } else if let Some(bytes) = file.bytes {
                match squigs::media::Asset::from_bytes(file.name, String::new(), bytes.to_vec()) {
                    Ok(asset) => self.add_asset(asset, point, ctx),
                    Err(error) => self.notify(ctx, error),
                }
            }
        }
        self.open_sketches(sketches);
        for node in &self.graph.nodes {
            if !squigs::live_media::is_live(node.module.kind) {
                continue;
            }
            let mut latest = None;
            if let Some(monitor) = self.audio.as_ref().and_then(|a| a.monitor(node.id)) {
                if let Some(queue) = &monitor.media {
                    while let Some(frame) = queue.pop() {
                        latest = Some(frame);
                    }
                }
            }
            if latest.is_none() && !self.live_previews.contains_key(&node.id) {
                latest = squigs::live_media::Frame::from_module(&node.module).map(|f| *f);
            }
            if let Some(frame) = latest {
                let entry = self
                    .live_previews
                    .entry(node.id)
                    .or_insert_with(|| (frame.clone(), None));
                if frame.image {
                    let pixels = frame.cells[..frame.len]
                        .iter()
                        .map(|&c| {
                            let [r, g, b] = squigs::live_media::rgb(c);
                            Color32::from_rgb(r, g, b)
                        })
                        .collect();
                    let image = egui::ColorImage {
                        size: [frame.width, frame.height],
                        pixels,
                    };
                    if let Some(texture) = &mut entry.1 {
                        texture.set(image, egui::TextureOptions::NEAREST);
                    } else {
                        entry.1 = Some(ctx.load_texture(
                            format!("live-{}", node.id),
                            image,
                            egui::TextureOptions::NEAREST,
                        ));
                    }
                } else {
                    entry.1 = None;
                }
                entry.0 = frame;
            }
        }
        self.live_previews.retain(|id, _| {
            self.graph
                .nodes
                .iter()
                .any(|n| n.id == *id && squigs::live_media::is_live(n.module.kind))
        });
        // Textures belong to the UI. Embedded assets are immutable and shared by history.
        for e in &self.project.elements {
            if let Some(data) = e.asset.as_ref().and_then(|a| a.prepared.as_ref()) {
                if let squigs::media::Content::Image {
                    rgba,
                    width,
                    height,
                } = &data.content
                {
                    self.media_textures.entry(data.key).or_insert_with(|| {
                        ctx.load_texture(
                            format!("asset-{}", data.key),
                            egui::ColorImage::from_rgba_unmultiplied(
                                [*width as usize, *height as usize],
                                rgba,
                            ),
                            egui::TextureOptions::LINEAR,
                        )
                    });
                }
            }
        }
        self.media_textures.retain(|key, _| {
            self.project.elements.iter().any(|e| {
                e.asset
                    .as_ref()
                    .and_then(|a| a.prepared.as_ref())
                    .is_some_and(|d| d.key == *key)
            })
        });
        if self.imports_pending > 0 || !self.pending_speech.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }
    fn queue_import(&mut self, path: PathBuf, point: Point, ctx: &egui::Context) {
        match self.media_worker.jobs.try_send(squigs::speech::Job::Import(
            path,
            point,
            self.audio_drop_target(point),
        )) {
            Ok(()) => {
                self.imports_pending += 1;
                self.notify(ctx, "Importing file…");
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
            Err(_) => self.notify(
                ctx,
                "Import queue is full. Try again when the current files finish.",
            ),
        }
    }
    fn audio_drop_target(&self, point: Point) -> Option<Id> {
        let pos = self.screen(point);
        self.shown()
            .rev()
            .find(|e| {
                self.bounds(e).is_some_and(|r| r.contains(pos))
                    && e.module().is_some_and(|m| {
                        matches!(
                            m.kind,
                            Kind::AudioFile
                                | Kind::Sampler
                                | Kind::Granular
                                | Kind::Wavetable
                                | Kind::Picture
                                | Kind::TextFx
                        )
                    })
            })
            .map(|e| e.id)
    }
    fn add_asset(&mut self, asset: squigs::media::Asset, point: Point, ctx: &egui::Context) {
        self.add_asset_to(asset, point, self.audio_drop_target(point), ctx);
    }
    fn add_asset_to(
        &mut self,
        asset: squigs::media::Asset,
        point: Point,
        target: Option<Id>,
        ctx: &egui::Context,
    ) {
        let target = target.filter(|&id| {
            self.project
                .element(id)
                .and_then(|e| e.module())
                .is_some_and(|m| {
                    matches!(
                        m.kind,
                        Kind::AudioFile
                            | Kind::Sampler
                            | Kind::Granular
                            | Kind::Wavetable
                            | Kind::Picture
                            | Kind::TextFx
                    )
                })
        });
        if let Some(kind) = target
            .and_then(|id| self.project.element(id))
            .and_then(|e| e.module())
            .map(|m| m.kind)
        {
            let data_type = asset.prepared.as_ref().map(|d| d.data_type());
            let accepts = if squigs::live_media::is_live(kind) {
                matches!(
                    data_type,
                    Some(squigs::media::DataType::Image | squigs::media::DataType::Text)
                )
            } else {
                data_type == Some(squigs::media::DataType::Audio)
            };
            if !accepts {
                self.notify(
                    ctx,
                    if squigs::live_media::is_live(kind) {
                        "Drop a picture or UTF-8 text file here."
                    } else {
                        "Drop an audio file here to replace the sample."
                    },
                );
                return;
            }
        }

        let total: usize = self
            .project
            .elements
            .iter()
            .filter(|e| Some(e.id) != target)
            .filter_map(|e| e.asset.as_ref())
            .map(|a| a.bytes.len())
            .sum();
        if total + asset.bytes.len() > 256 * 1024 * 1024 {
            self.notify(
                ctx,
                "This sketch has reached the 256 MB embedded source limit.",
            );
            return;
        }
        self.close_inspector();
        let before = self.project.clone();
        if let Some(id) = target {
            self.project.element_mut(id).unwrap().asset = Some(asset);
            self.selection = [id].into_iter().collect();
            self.history.record(before, &self.project);
            self.notify(ctx, "Source replaced · connections and controls kept · Undo restores the previous source");
            return;
        }
        let kind = asset.prepared.as_ref().map(|d| d.data_type());
        let label = match kind {
            Some(squigs::media::DataType::Audio) => "AUDIO FILE",
            Some(squigs::media::DataType::Image) => "PICTURE",
            Some(squigs::media::DataType::Text) => "TEXT FX",
            _ => "BINARY FILE",
        };
        let live_kind = match kind {
            Some(squigs::media::DataType::Image) => Some(Kind::Picture),
            Some(squigs::media::DataType::Text) => Some(Kind::TextFx),
            _ => None,
        };
        let id = self.project.add(
            Drawing::Rectangle {
                position: point,
                size: live_kind.map(module_size).unwrap_or([280.0, 190.0]),
                text: if label == "AUDIO FILE" {
                    "AUDIO FILE\nLOOP 0".into()
                } else {
                    label.into()
                },
            },
            self.color,
        );
        let notice = asset.prepared.as_ref().and_then(|d| d.notice.clone());
        let e = self.project.element_mut(id).unwrap();
        e.asset = Some(asset);
        e.compact = true;
        e.exposed = Some(if live_kind.is_some() {
            vec![Param::Feedback, Param::Freeze, Param::FrameRate]
        } else {
            vec![]
        });
        self.selection = [id].into_iter().collect();
        self.history.record(before, &self.project);
        self.notify(
            ctx,
            notice
                .unwrap_or_else(|| "File imported · connect an output or click the blue +".into()),
        );
    }
    fn plus_hit(&self, point: Point) -> Option<Id> {
        let pos = self.screen(point);
        self.shown().rev().find_map(|e| {
            e.frame()?;
            e.module()?;
            Rect::from_center_size(self.plus_position(e)?, Vec2::splat(20.0 * self.zoom))
                .contains(pos)
                .then_some(e.id)
        })
    }
    fn ghost_rect(&self, id: Id, param: Param) -> Option<Rect> {
        self.project
            .ghost_parameter_bounds(id, param)
            .map(|(position, size)| {
                Rect::from_min_size(self.screen(position), Vec2::from(size) * self.zoom)
            })
    }
    fn toggle_parameter(&mut self, id: Id, param: Param) {
        let Some(module) = self.project.element(id).and_then(|e| e.module()) else {
            return;
        };
        let before = self.project.clone();
        let e = self.project.element_mut(id).unwrap();
        let visible = e
            .exposed
            .get_or_insert_with(|| module.kind.parameters().to_vec());
        if visible.contains(&param) {
            visible.retain(|p| *p != param);
        } else {
            visible.push(param);
        }
        e.parameter_offsets.clear();
        self.history.record(before, &self.project);
    }
    fn ghost_hit(&self, point: Point) -> Option<(Id, Param)> {
        let id = self.parameter_menu?;
        let module = self.project.element(id)?.module()?;
        let pos = self.screen(point);
        module
            .kind
            .parameters()
            .iter()
            .find(|&&param| self.ghost_rect(id, param).is_some_and(|r| r.contains(pos)))
            .map(|&param| (id, param))
    }
    fn paint_live_media(&self, p: &egui::Painter, e: &Element, r: Rect, m: &parser::Module) {
        let p = p.with_clip_rect(r.shrink(6.0 * self.zoom));
        p.text(
            r.min + Vec2::new(12.0, 10.0) * self.zoom,
            Align2::LEFT_TOP,
            if m.kind == Kind::Picture {
                "PICTURE"
            } else {
                "TEXT FX"
            },
            sketch_font(21.0 * self.zoom),
            color(MINT),
        );
        if e.expanded_size.is_some() {
            return;
        }
        let area = Rect::from_min_max(
            r.min + Vec2::new(12.0, 42.0) * self.zoom,
            r.max - Vec2::new(58.0, 28.0) * self.zoom,
        );
        if area.width() < 5.0 || area.height() < 5.0 {
            return;
        }
        if let Some((frame, texture)) = self.live_previews.get(&e.id) {
            if let Some(texture) = texture {
                let scale =
                    (area.width() / frame.width as f32).min(area.height() / frame.height as f32);
                let dest = Rect::from_center_size(
                    area.center(),
                    Vec2::new(frame.width as f32, frame.height as f32) * scale,
                );
                p.image(
                    texture.id(),
                    dest,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                if let Some(monitor) = self.audio.as_ref().and_then(|a| a.monitor(e.id)) {
                    let at = Pos2::new(
                        dest.left() + dest.width() * monitor.value(Output::Phase).clamp(0.0, 1.0),
                        dest.top() + dest.height() * monitor.parameter(Param::Y).clamp(0.0, 1.0),
                    );
                    p.circle_stroke(at, 3.0 * self.zoom, Stroke::new(1.0, Color32::WHITE));
                }
            } else {
                let text = if frame.len == 0 {
                    "Type words or connect a picture / text source".to_owned()
                } else {
                    frame.text()
                };
                let galley = p.layout(
                    text,
                    FontId::monospace(14.0 * self.zoom),
                    color(INK),
                    area.width(),
                );
                p.with_clip_rect(area).galley(area.min, galley, color(INK));
            }
        }
        p.text(
            Pos2::new(area.left(), r.bottom() - 8.0 * self.zoom),
            Align2::LEFT_BOTTOM,
            "Live result · + for controls",
            FontId::proportional(10.0 * self.zoom),
            MUTED,
        );
    }
    fn paint_media(&self, p: &egui::Painter, e: &Element, r: Rect) {
        let Some(m) = e.module() else {
            return;
        };
        if squigs::live_media::is_live(m.kind) {
            self.paint_live_media(p, e, r, &m);
            return;
        }
        let Some(data) = m.data.as_ref() else {
            return;
        };
        let source_name = e.asset.as_ref().map(|a| a.name.as_str()).unwrap_or("Text");
        let title = match m.kind {
            Kind::Sampler => format!("SAMPLER · {source_name}"),
            Kind::Granular => format!("GRANULAR · {source_name}"),
            Kind::Wavetable => format!("WAVETABLE · {source_name}"),
            _ => source_name.to_string(),
        };
        let p = p.with_clip_rect(r.shrink(6.0 * self.zoom));
        p.text(
            r.left_top() + Vec2::new(12.0, 10.0) * self.zoom,
            Align2::LEFT_TOP,
            title,
            sketch_font(21.0 * self.zoom),
            color(INK),
        );
        if e.expanded_size.is_some() {
            return;
        }
        let area = Rect::from_min_max(
            r.min + Vec2::new(12.0, 42.0) * self.zoom,
            r.max - Vec2::new(58.0, 12.0) * self.zoom,
        );
        if area.width() < 5.0 || area.height() < 5.0 {
            return;
        }
        match &data.content {
            squigs::media::Content::Image { width, height, .. } => {
                if let Some(texture) = self.media_textures.get(&data.key) {
                    let factor = (area.width() / *width as f32).min(area.height() / *height as f32);
                    let dest = Rect::from_center_size(
                        area.center(),
                        Vec2::new(*width as f32, *height as f32) * factor,
                    );
                    p.image(
                        texture.id(),
                        dest,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
            }
            squigs::media::Content::Audio { .. } => {
                ink::dotted(&p, area.left_center(), area.right_center(), self.zoom);
                for (i, [lo, hi]) in data.waveform.iter().enumerate() {
                    let x =
                        area.left() + area.width() * i as f32 / data.waveform.len().max(1) as f32;
                    p.line_segment(
                        [
                            Pos2::new(x, area.center().y - lo * area.height() * 0.45),
                            Pos2::new(x, area.center().y - hi * area.height() * 0.45),
                        ],
                        Stroke::new(1.0, color(MINT)),
                    );
                }
                if let Some(monitor) = self.audio.as_ref().and_then(|a| a.monitor(e.id)) {
                    let x =
                        area.left() + area.width() * monitor.value(Output::Phase).clamp(0.0, 1.0);
                    p.line_segment(
                        [Pos2::new(x, area.top()), Pos2::new(x, area.bottom())],
                        Stroke::new(1.6, ACCENT),
                    );
                }
            }
            squigs::media::Content::Text { text, .. } => {
                let preview: String = text.chars().take(400).collect();
                let galley = p.layout(
                    preview,
                    FontId::proportional(13.0 * self.zoom),
                    color(INK),
                    area.width(),
                );
                p.with_clip_rect(area).galley(area.min, galley, color(INK));
            }
            squigs::media::Content::Bytes(bytes) => {
                let preview = bytes
                    .iter()
                    .take(64)
                    .enumerate()
                    .map(|(i, b)| format!("{b:02X}{}", if i % 8 == 7 { "\n" } else { " " }))
                    .collect::<String>();
                let galley = p.layout(
                    preview,
                    FontId::monospace(11.0 * self.zoom),
                    color(PARAMETER),
                    area.width(),
                );
                p.with_clip_rect(area)
                    .galley(area.min, galley, color(PARAMETER));
            }
        }
    }

    fn sync_graph(&mut self) {
        if self.gesture.is_none() && self.edit_before.is_none() {
            self.project.update_frames();
        }
        self.project.update_lines();
        let mut graph = Graph::from_project(&self.project);
        for node in &mut graph.nodes {
            if node.module.kind == Kind::Tts && !node.module.speech.is_empty() {
                let key = squigs::media::fingerprint(node.module.speech.as_bytes());
                if let Some(Ok(pcm)) = self.speech_cache.get(&key) {
                    node.module.speech_pcm = Some(pcm.clone());
                } else if self.speech_cache.len() + self.pending_speech.len() < 32
                    && !self.speech_cache.contains_key(&key)
                    && !self.pending_speech.contains(&key)
                    && self
                        .media_worker
                        .jobs
                        .try_send(squigs::speech::Job::Speak(
                            key,
                            node.module.speech.to_string(),
                        ))
                        .is_ok()
                {
                    self.pending_speech.insert(key);
                }
            }
        }
        if !self.pending_speech.is_empty() || self.imports_pending > 0 {
            self.context
                .request_repaint_after(std::time::Duration::from_millis(50));
        }
        if graph != self.graph {
            if let Some(a) = &self.audio {
                a.update(&graph);
            }
            self.graph = graph;
        }
        if let Some(a) = &self.audio {
            a.collect();
        }
    }

    fn titlebar(&mut self, ctx: &egui::Context) {
        let name = if self.project.title.trim().is_empty() {
            "Untitled sketch"
        } else {
            self.project.title.trim()
        }
        .to_owned();
        let title = format!("{}{} — Squigs", name, if self.dirty() { " •" } else { "" });
        if self.window_title != title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.window_title = title;
        }
        egui::TopBottomPanel::top("native-titlebar")
            .exact_height(TITLEBAR_HEIGHT)
            .frame(egui::Frame::new().fill(CHROME))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                ui.painter().hline(
                    rect.x_range(),
                    rect.bottom() - 0.5,
                    Stroke::new(1.0, BORDER),
                );
                // The whole bar moves the window; the buttons on it are added later, so they
                // are on top and take their own clicks.
                let drag_rect = Rect::from_min_max(rect.min + Vec2::new(84.0, 0.0), rect.max);
                let drag = ui.interact(
                    drag_rect,
                    ui.id().with("window-drag"),
                    Sense::click_and_drag(),
                );
                if drag.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                if drag.double_clicked() {
                    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                }
                drag.on_hover_text(format!(
                    "Squigs · {name}{}",
                    if self.dirty() {
                        " · Unsaved changes"
                    } else {
                        ""
                    }
                ));
                // Leave the native traffic-light area entirely to AppKit.
                let mut left = rect.left() + 86.0;
                if self.sidebar.is_none() {
                    let show = Rect::from_min_size(
                        Pos2::new(left, rect.center().y - 14.0),
                        Vec2::splat(28.0),
                    );
                    if icon_button_at(ui, show, Icon::Panel, "Show the menu", false).clicked() {
                        self.show_sidebar();
                    }
                    left += 36.0;
                }
                let right = self.transport_bar(ui, ctx, rect);
                let tools = self.tools_bar(ui, rect, left + 150.0, right - 16.0);
                // The sketch's name, in whatever room the tools leave.
                let room = tools - 16.0 - left;
                if room > 60.0 {
                    let y = rect.center().y;
                    let mark = Rect::from_center_size(Pos2::new(left + 9.0, y), Vec2::splat(22.0));
                    let about = ui
                        .interact(mark, ui.id().with("about-mark"), Sense::click())
                        .on_hover_text("About Squigs");
                    ui.painter().image(
                        self.logo.id(),
                        mark.shrink(2.0),
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        if about.hovered() {
                            Color32::WHITE
                        } else {
                            Color32::from_gray(225)
                        },
                    );
                    if about.clicked() {
                        self.about = true;
                    }
                    let state = if self.dirty() {
                        "· unsaved"
                    } else {
                        "· saved"
                    };
                    let state = ui.painter().layout_no_wrap(
                        state.into(),
                        FontId::proportional(11.5),
                        MUTED,
                    );
                    let mut job = egui::text::LayoutJob::simple_singleline(
                        name.to_owned(),
                        FontId::proportional(13.0),
                        color(INK),
                    );
                    job.wrap.max_width = (room - 28.0 - state.size().x - 8.0).max(30.0);
                    job.wrap.max_rows = 1;
                    job.wrap.break_anywhere = true;
                    let galley = ui.painter().layout_job(job);
                    let x = left + 26.0;
                    let width = galley.size().x;
                    ui.painter().galley(
                        Pos2::new(x, y - galley.size().y * 0.5),
                        galley,
                        color(INK),
                    );
                    if room - 28.0 - width > state.size().x + 8.0 {
                        ui.painter().galley(
                            Pos2::new(x + width + 6.0, y - state.size().y * 0.5),
                            state,
                            MUTED,
                        );
                    }
                }
            });
    }

    /// The drawing tools and the ink, in one pill in the middle of the title bar. Returns
    /// its left edge.
    fn tools_bar(&mut self, ui: &mut egui::Ui, bar: Rect, min_left: f32, max_right: f32) -> f32 {
        const TOOLS: [(Tool, &str); 8] = [
            (Tool::Select, "Select · V / 1"),
            (Tool::Hand, "Hand · H / 2"),
            (Tool::Rectangle, "Box · R / 3"),
            (Tool::Arrow, "Cable · A / 4"),
            (Tool::Text, "Text · T / 5"),
            (Tool::Pencil, "Draw · P / 6"),
            (Tool::Line, "Line · L / 7"),
            (Tool::Frame, "Frame · F / 8"),
        ];
        let room = (max_right - min_left).max(0.0);
        let button = ((room - 6.0 - 11.0) / 9.0).clamp(22.0, 32.0);
        let width = button * 9.0 + 6.0 + 11.0;
        let center = bar.center().x.clamp(
            min_left + width / 2.0,
            (max_right - width / 2.0).max(min_left + width / 2.0),
        );
        let pill =
            Rect::from_center_size(Pos2::new(center, bar.center().y), Vec2::new(width, 30.0));
        ui.painter().rect(
            pill,
            8.0,
            Color32::from_rgb(32, 34, 41),
            Stroke::new(1.0, BORDER),
            StrokeKind::Inside,
        );
        let mut x = pill.left() + 3.0;
        for (tool, label) in TOOLS {
            let r = Rect::from_min_size(
                Pos2::new(x, pill.top() + 2.0),
                Vec2::new(button, pill.height() - 4.0),
            );
            x += button;
            let response = ui.interact(r, egui::Id::new(("tool", label)), Sense::click());
            let on = self.tool == tool;
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::Button, true, on, label)
            });
            if on || response.hovered() {
                ui.painter().rect_filled(
                    r,
                    6.0,
                    if on {
                        Color32::from_rgb(58, 52, 86)
                    } else {
                        Color32::from_rgb(44, 45, 56)
                    },
                );
            }
            let ink = if on {
                Color32::from_rgb(217, 208, 255)
            } else if response.hovered() {
                Color32::from_rgb(208, 200, 248)
            } else {
                ACCENT
            };
            tool_glyph(ui.painter(), r.center(), tool, ink);
            if response.clicked() {
                self.close_inspector();
                self.tool = tool;
                self.gesture = None;
            }
            response.on_hover_text(format!("{label}\n{}", tool.hint()));
        }
        ui.painter().vline(
            x + 5.0,
            (pill.top() + 8.0)..=(pill.bottom() - 8.0),
            Stroke::new(1.0, BORDER),
        );
        x += 11.0;
        let r = Rect::from_min_size(
            Pos2::new(x, pill.top() + 2.0),
            Vec2::new(button, pill.height() - 4.0),
        );
        let response = ui.interact(r, egui::Id::new("ink-color"), Sense::click());
        if response.hovered() {
            ui.painter()
                .rect_filled(r, 6.0, Color32::from_rgb(44, 45, 56));
        }
        ui.painter()
            .circle_filled(r.center(), 6.0, color(self.color));
        let popup = egui::Id::new("ink-popup");
        if response.clicked() {
            ui.memory_mut(|m| m.toggle_popup(popup));
        }
        let response = response.on_hover_text("Ink color");
        egui::popup::popup_below_widget(
            ui,
            popup,
            &response,
            egui::PopupCloseBehavior::CloseOnClickOutside,
            |ui| {
                ui.label("Ink color");
                ui.horizontal(|ui| {
                    for ink in [
                        INK,
                        MINT,
                        LILAC,
                        [226, 177, 134],
                        [221, 147, 162],
                        [138, 180, 221],
                    ] {
                        if ui
                            .button(egui::RichText::new("•").color(color(ink)).size(22.0))
                            .clicked()
                        {
                            self.color = ink;
                            let before = self.project.clone();
                            for e in &mut self.project.elements {
                                if self.selection.contains(&e.id) {
                                    e.color = ink;
                                }
                            }
                            self.history.record(before, &self.project);
                            ui.memory_mut(|m| m.close_popup());
                        }
                    }
                });
            },
        );
        pill.left()
    }

    /// Restart, Play, Record, the time and a level meter, at the right of the title bar.
    /// Returns the left edge of what it drew.
    fn transport_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, bar: Rect) -> f32 {
        let enabled = self.audio.is_some();
        let y = bar.center().y;
        let dim = |c: Color32| c.gamma_multiply(if enabled { 1.0 } else { 0.35 });
        let mut x = bar.right() - 12.0;
        // Level meter: seven bars, the last two amber.
        let level = self.audio.as_ref().map_or(0.0, |a| a.level());
        let lit = if self.playing && level > 0.0 {
            (((20.0 * level.log10()) + 48.0) / 48.0 * 7.0).clamp(0.0, 7.0)
        } else {
            0.0
        };
        x -= 7.0 * 5.0;
        for i in 0..7 {
            let h = 5.0 + i as f32 * 1.4;
            let r = Rect::from_min_size(
                Pos2::new(x + i as f32 * 5.0, y + 7.0 - h),
                Vec2::new(3.0, h),
            );
            let ink = if (i as f32) < lit.round() {
                if i >= 5 {
                    Color32::from_rgb(226, 177, 134)
                } else {
                    color(MINT)
                }
            } else {
                Color32::from_rgb(48, 50, 59)
            };
            ui.painter().rect_filled(r, 1.0, ink);
        }
        x -= 10.0;
        // Time: the recording's length, or how long it has been playing.
        let now = ctx.input(|i| i.time);
        let (seconds, recording) = if self.recording.is_some() {
            ((now - self.recording_started).max(0.0), true)
        } else if self.playing {
            ((now - self.play_started).max(0.0), false)
        } else {
            (0.0, false)
        };
        let text = format!(
            "{:02}:{:04.1}",
            (seconds / 60.0).floor() as u64,
            seconds % 60.0
        );
        let galley = ui.painter().layout_no_wrap(
            text,
            FontId::monospace(12.0),
            if recording {
                Color32::from_rgb(239, 112, 128)
            } else if self.playing {
                color(INK)
            } else {
                MUTED
            },
        );
        x -= galley.size().x;
        ui.painter()
            .galley(Pos2::new(x, y - galley.size().y / 2.0), galley, color(INK));
        x -= 12.0;
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        // Record.
        let r = Rect::from_min_max(Pos2::new(x - 28.0, y - 13.0), Pos2::new(x, y + 13.0));
        x = r.left() - 2.0;
        let red = dim(Color32::from_rgb(239, 112, 128));
        let response = ui.interact(r, egui::Id::new("transport-record"), sense);
        let active = self.recording.is_some();
        if response.hovered() || active {
            ui.painter()
                .rect_filled(r, 6.0, red.gamma_multiply(if active { 0.22 } else { 0.12 }));
        }
        if active {
            ui.painter().rect_filled(
                Rect::from_center_size(r.center(), Vec2::splat(9.0)),
                1.5,
                red,
            );
        } else {
            ui.painter().circle_filled(r.center(), 5.5, red);
        }
        let label = if active {
            "Stop recording · save lossless stereo WAV"
        } else {
            "Record stereo WAV · choose a file to begin"
        };
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
        if response.on_hover_text(label).clicked() {
            if active {
                self.finish_recording(ctx);
            } else {
                self.start_recording(ctx);
            }
        }
        // Play.
        let r = Rect::from_min_max(Pos2::new(x - 34.0, y - 13.0), Pos2::new(x, y + 13.0));
        x = r.left() - 2.0;
        let mint = dim(color(MINT));
        let response = ui.interact(r, egui::Id::new("transport-play"), sense);
        ui.painter().rect_filled(
            r,
            7.0,
            mint.gamma_multiply(if self.playing {
                0.32
            } else if response.hovered() {
                0.24
            } else {
                0.16
            }),
        );
        let c = r.center();
        if self.playing {
            ui.painter()
                .rect_filled(Rect::from_center_size(c, Vec2::splat(9.0)), 1.0, mint);
        } else {
            ui.painter().add(egui::Shape::convex_polygon(
                vec![
                    c + Vec2::new(-3.5, -6.0),
                    c + Vec2::new(6.0, 0.0),
                    c + Vec2::new(-3.5, 6.0),
                ],
                mint,
                Stroke::NONE,
            ));
        }
        let label = if self.playing {
            "Stop and reset · Space"
        } else {
            "Play from beginning · Space"
        };
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
        if response.on_hover_text(label).clicked() {
            self.toggle_playback(ctx);
        }
        // Restart.
        let r = Rect::from_min_max(Pos2::new(x - 28.0, y - 13.0), Pos2::new(x, y + 13.0));
        x = r.left();
        let response = ui.interact(r, egui::Id::new("transport-restart"), sense);
        if response.hovered() {
            ui.painter()
                .rect_filled(r, 6.0, Color32::from_rgb(44, 45, 56));
        }
        let ink = dim(color(INK));
        let c = r.center();
        ui.painter().line_segment(
            [c + Vec2::new(-5.0, -5.5), c + Vec2::new(-5.0, 5.5)],
            Stroke::new(1.6, ink),
        );
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                c + Vec2::new(-3.0, 0.0),
                c + Vec2::new(5.0, -5.5),
                c + Vec2::new(5.0, 5.5),
            ],
            ink,
            Stroke::NONE,
        ));
        let label = "Restart clocks, sequences and speech from the beginning";
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
        if response.on_hover_text(label).clicked() {
            if let Some(audio) = &self.audio {
                audio.restart();
            }
        }
        // Sound load, while it matters.
        if let Some((text, late)) = self.load_text(ctx) {
            let galley = ui.painter().layout_no_wrap(
                text,
                FontId::proportional(11.0),
                if late {
                    Color32::from_rgb(239, 112, 128)
                } else {
                    MUTED
                },
            );
            x -= 10.0 + galley.size().x;
            ui.painter()
                .galley(Pos2::new(x, y - galley.size().y / 2.0), galley, MUTED);
        }
        x
    }

    fn sketch_name_ui(&self, ui: &mut egui::Ui) {
        let title = egui::RichText::new(&self.project.title).size(15.0);
        ui.add(egui::Label::new(title.color(color(INK))).truncate());
        let state = if self.dirty() {
            "Unsaved changes"
        } else {
            "All changes saved"
        };
        let file = self.path.as_deref().and_then(|p| p.file_name());
        let text = match file {
            Some(file) => format!("{} · {state}", file.to_string_lossy()),
            None => state.into(),
        };
        let text = egui::RichText::new(text).size(11.5).color(MUTED);
        let label = ui.add(egui::Label::new(text).truncate());
        if let Some(path) = &self.path {
            label.on_hover_text(path.display().to_string());
        }
    }
    fn projects_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        inset(ui, |ui| self.sketch_name_ui(ui));
        ui.add_space(10.0);
        let row = |ui: &mut egui::Ui, text: &str, shortcut: &str| {
            Row {
                shortcut,
                ..Row::new(text)
            }
            .show(ui, ("project", text))
            .clicked()
        };
        if row(ui, "New sketch", "⌘N") {
            self.request(PendingAction::New);
        }
        if row(ui, "Open sketch…", "⌘O") {
            self.request(PendingAction::Open);
        }
        if row(ui, "Save", "⌘S") {
            self.save(ctx, false);
        }
        if row(ui, "Save as…", "Shift ⌘S") {
            self.save(ctx, true);
        }
        if row(ui, "Import files…", "") {
            if let Some(paths) = rfd::FileDialog::new().pick_files() {
                let point = self.world(self.canvas.center());
                for (i, path) in paths.into_iter().enumerate() {
                    self.queue_import(
                        path,
                        [point[0] + i as f32 * 28.0, point[1] + i as f32 * 28.0],
                        ctx,
                    );
                }
            }
        }
        ui.add_space(14.0);
        egui::TopBottomPanel::bottom("projects-note")
            .show_separator_line(false)
            .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(0, 10)))
            .show_inside(ui, |ui| heading(ui, "Your sketches stay on your Mac."));
        self.recent_ui(ui, ctx);
    }

    fn recipes_ui(&mut self, ui: &mut egui::Ui) {
        search_field(ui, &mut self.example_query, "Search examples");
        ui.add_space(6.0);
        let query = self.example_query.trim().to_lowercase();
        let searching = !query.is_empty();
        let boards: Vec<(&str, PendingAction)> = [
            ("Draw a sound · first steps", PendingAction::Lesson),
            ("Pictures, words & feedback", PendingAction::LiveMedia),
            ("Samples & grain clouds", PendingAction::Samples),
            (
                "Imaginary materials · resonator bank",
                PendingAction::Resonators,
            ),
            ("Keys, notes & stereo", PendingAction::Instruments),
            ("Anything into sound · speech demo", PendingAction::Media),
            ("A little signal, a little motion", PendingAction::Example),
            ("Sound sketches · planning board", PendingAction::Planning),
            ("Sequence sketches", PendingAction::Sequencing),
        ]
        .into_iter()
        .chain(
            squigs::boards::BOARDS
                .iter()
                .enumerate()
                .map(|(index, (label, _))| (*label, PendingAction::Board(index))),
        )
        .filter(|(label, _)| label.to_lowercase().contains(&query))
        .collect();
        let recipes: Vec<_> = catalog::RECIPES
            .iter()
            .filter(|(title, text)| {
                title.to_lowercase().contains(&query) || text.to_lowercase().contains(&query)
            })
            .collect();
        egui::ScrollArea::vertical()
            .id_salt("example-list")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if boards.is_empty() && recipes.is_empty() {
                    ui.add_space(8.0);
                    heading(ui, "No matching examples.");
                }
                if !boards.is_empty() && self.group(ui, "Boards", searching) {
                    for (label, action) in boards {
                        let row = Row {
                            icon: Some(Icon::Board),
                            detail: "Open",
                            ..Row::new(label)
                        };
                        if row.show(ui, ("board", label)).clicked() {
                            self.request(action);
                        }
                    }
                }
                if !recipes.is_empty() && self.group(ui, "Recipes", searching) {
                    for (title, text) in recipes {
                        let response = Row {
                            icon: Some(Icon::Recipe),
                            detail: "Insert",
                            drag: true,
                            ..Row::new(title)
                        }
                        .show(ui, ("recipe", title));
                        response.dnd_set_drag_payload(RecipeDrag(title));
                        let help = format!("{text}\n\nClick to insert, or drag onto the canvas.");
                        help_beside(ui, &response, &help);
                        if response.clicked() {
                            self.insert_recipe(title, None);
                        }
                    }
                }
                ui.add_space(12.0);
            });
    }
    /// Adds a recipe as one undo step, centered on `point` (or the view) and moved to
    /// free space below if something is there.
    fn insert_recipe(&mut self, title: &str, point: Option<Point>) {
        let Some(patch) = squigs::recipes::build(title) else {
            return;
        };
        self.close_inspector();
        let before = self.project.clone();
        let rects = |p: &Project| -> Vec<Rect> {
            p.elements
                .iter()
                .filter_map(|e| match &e.drawing {
                    Drawing::Rectangle { position, size, .. } => Some(Rect::from_min_size(
                        Pos2::from(*position),
                        Vec2::from(*size),
                    )),
                    Drawing::Text { position, text } => {
                        let width = text.lines().map(|l| l.chars().count()).max().unwrap_or(0);
                        Some(Rect::from_min_size(
                            Pos2::from(*position),
                            Vec2::new(
                                width as f32 * e.font_size * 0.5,
                                text.lines().count() as f32 * e.font_size * 1.3,
                            ),
                        ))
                    }
                    _ => None,
                })
                .collect()
        };
        // Room for the parameter boxes above each module.
        let added = rects(&patch)
            .into_iter()
            .fold(Rect::NOTHING, |a, b| a.union(b))
            .expand2(Vec2::new(30.0, 60.0));
        let center = point.unwrap_or_else(|| self.world(self.canvas.center()));
        let mut delta = Pos2::from(center) - added.center();
        let existing = rects(&self.project);
        while let Some(hit) = existing
            .iter()
            .find(|r| r.intersects(added.translate(delta)))
        {
            delta.y = hit.bottom() + 1.0 - added.top();
        }
        let ids = self.project.merge(patch, [delta.x, delta.y]);
        self.history.record(before, &self.project);
        self.tool = Tool::Select;
        self.selection = ids.into_iter().collect();
        self.sync_graph();
    }

    fn settings_ui(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .id_salt("settings")
            .auto_shrink([false, false])
            .show(ui, |ui| self.settings_list_ui(ui));
    }
    fn settings_list_ui(&mut self, ui: &mut egui::Ui) {
        let row = |ui: &mut egui::Ui, text: &str, shortcut: &str| {
            Row {
                shortcut,
                ..Row::new(text)
            }
            .show(ui, ("setting", text))
            .clicked()
        };
        heading(ui, "Canvas");
        inset(ui, |ui| {
            ui.checkbox(&mut self.grid, "Dotted canvas");
            let mut show = self.settings.show_signals;
            if ui.checkbox(&mut show, "Cables show signals").changed() {
                self.change_settings(|s| s.show_signals = show);
            }
        });
        if row(ui, "Fit drawing", "Shift 1") {
            self.fit();
        }
        if row(ui, "Undo", "⌘Z") {
            self.undo();
        }
        if row(ui, "Redo", "Shift ⌘Z") {
            self.redo();
        }
        ui.add_space(16.0);
        heading(ui, "Audio");
        inset(ui, |ui| self.audio_settings_ui(ui));
        ui.add_space(4.0);
        if row(ui, "Reconnect audio device", "") {
            self.retry_audio();
        }
        if row(ui, "Restart patch", "") {
            if let Some(a) = &self.audio {
                a.restart();
            }
        }
        self.midi_settings_ui(ui);
        self.costs_ui(ui);
        ui.add_space(16.0);
        heading(ui, "Help");
        if row(ui, "Keyboard & module guide", "F1") {
            self.help = true;
        }
        if row(ui, "About Squigs", "") {
            self.about = true;
        }
        ui.add_space(12.0);
    }

    /// Squigs ▸ About: the icon, the name, the version, and the SpaceKidLabs lockup. The
    /// only place the maker's logo shows in the app.
    fn about_ui(&mut self, ctx: &egui::Context) {
        let modal = egui::Modal::new("about".into())
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(27, 28, 33))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(46, 48, 56)))
                    .corner_radius(14.0)
                    .inner_margin(egui::Margin::symmetric(36, 28)),
            )
            .show(ctx, |ui| {
                ui.set_width(300.0);
                ui.vertical_centered(|ui| {
                    ui.add(egui::Image::new(&self.app_icon).fit_to_exact_size(Vec2::splat(104.0)));
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new("Squigs")
                            .font(sketch_font(36.0))
                            .color(Color32::WHITE),
                    );
                    ui.label(
                        egui::RichText::new(format!("Version {}", env!("CARGO_PKG_VERSION")))
                            .size(12.0)
                            .color(MUTED),
                    );
                    ui.add_space(22.0);
                    let [w, h] = self.lockup.size();
                    ui.add(
                        egui::Image::new(&self.lockup)
                            .fit_to_exact_size(Vec2::new(w as f32 / 3.0, h as f32 / 3.0)),
                    );
                    ui.add_space(20.0);
                    let links = [
                        ("spacekidlabs.com", "https://spacekidlabs.com"),
                        ("Tip jar", "https://ko-fi.com/spacekidlabs"),
                        ("Source", "https://github.com/SpacekidLabs/squigs"),
                    ];
                    let gap = 16.0;
                    let width = links
                        .iter()
                        .map(|(t, _)| {
                            ui.painter()
                                .layout_no_wrap((*t).into(), FontId::proportional(12.5), ACCENT)
                                .size()
                                .x
                        })
                        .sum::<f32>()
                        + gap * (links.len() - 1) as f32;
                    ui.horizontal(|ui| {
                        ui.add_space(((ui.available_width() - width) * 0.5).max(0.0));
                        ui.spacing_mut().item_spacing.x = gap;
                        for (text, url) in links {
                            let link = ui.add(
                                egui::Label::new(
                                    egui::RichText::new(text).size(12.5).color(ACCENT),
                                )
                                .sense(Sense::click()),
                            );
                            if link
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                ctx.open_url(egui::OpenUrl::new_tab(url));
                            }
                        }
                    });
                });
            });
        if modal.should_close() {
            self.about = false;
        }
    }

    fn toggle_playback(&mut self, ctx: &egui::Context) {
        if self.audio.is_none() {
            if self.audio_error.is_some() {
                self.notify(ctx, "Audio unavailable · use Retry audio");
            }
            return;
        }
        self.playing = !self.playing;
        if self.playing {
            self.play_started = ctx.input(|i| i.time);
        }
        if !self.playing {
            self.finish_recording(ctx);
        }
        if let Some(a) = &self.audio {
            a.play(self.playing);
        }
    }

    fn start_recording(&mut self, ctx: &egui::Context) {
        let Some(a) = &self.audio else {
            return;
        };
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Wave audio", &["wav"])
            .set_file_name("Sketch.wav")
            .save_file()
        else {
            return;
        };
        match Recording::start(&path, a.sample_rate as u32, a.shared.capture.clone()) {
            Ok(recording) => {
                self.recording = Some(recording);
                self.recording_started = ctx.input(|i| i.time);
                if !self.playing {
                    self.play_started = self.recording_started;
                }
                self.playing = true;
                a.play(true);
            }
            Err(error) => self.notify(ctx, format!("Could not record: {error}")),
        }
    }

    fn finish_recording(&mut self, ctx: &egui::Context) {
        if let Some(recording) = self.recording.take() {
            match recording.stop() {
                Ok(path) => self.notify(ctx, format!("WAV saved · {}", path.display())),
                Err(error) => self.notify(ctx, format!("Recording stopped: {error}")),
            }
        }
    }

    fn notices(&mut self, ctx: &egui::Context) {
        let recent = !self.message.is_empty() && ctx.input(|i| i.time) - self.message_time < 8.0;
        if recent || !self.graph.warnings.is_empty() {
            // Above the lesson's card.
            let up = if self.lesson.is_some() { 165.0 } else { 18.0 };
            egui::Area::new("notice".into())
                .anchor(Align2::CENTER_BOTTOM, [0.0, -up])
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    floating_frame().show(ui, |ui| {
                        if recent {
                            ui.label(&self.message);
                        }
                        if !self.graph.warnings.is_empty() {
                            ui.colored_label(Color32::from_rgb(226, 177, 134), "⚠ Routing")
                                .on_hover_text(self.graph.warnings.join("\n"));
                        }
                    });
                });
            if recent {
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
            }
        }
    }

    fn canvas_ui(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG))
            .show(ctx, |ui| {
                self.canvas = ui.max_rect();
                if !self.fitted {
                    self.fit();
                    self.fitted = true;
                }
                let response = ui.allocate_rect(self.canvas, Sense::click_and_drag());
                self.library_drop(&response, ctx);
                let painter = ui.painter_at(self.canvas);
                if self.grid {
                    let spacing = 30.0 * self.zoom;
                    if spacing > 9.0 {
                        let offset = self.canvas.min + self.pan;
                        let x = self.canvas.left()
                            + (offset.x - self.canvas.left()).rem_euclid(spacing);
                        let y =
                            self.canvas.top() + (offset.y - self.canvas.top()).rem_euclid(spacing);
                        for i in 0..=(self.canvas.width() / spacing) as i32 {
                            for j in 0..=(self.canvas.height() / spacing) as i32 {
                                painter.circle_filled(
                                    Pos2::new(x + i as f32 * spacing, y + j as f32 * spacing),
                                    0.75,
                                    Color32::from_rgb(45, 46, 56),
                                );
                            }
                        }
                    }
                }
                for e in self.shown().filter(|e| e.group.is_some() && !e.is_collapsed()) {
                    self.paint_element(&painter, e);
                }
                // Cables sit behind the modules and their readable parameter chips.
                for e in self
                    .shown()
                    .filter(|e| matches!(e.drawing, Drawing::Arrow { .. }))
                {
                    self.paint_element(&painter, e);
                }
                for e in self
                    .shown()
                    .filter(|e| !matches!(e.drawing, Drawing::Arrow { .. }))
                    .filter(|e| e.group.is_none() || e.is_collapsed())
                {
                    self.paint_element(&painter, e);
                }
                self.paint_gesture(&painter);

                if response.hovered() {
                    let scroll = ctx.input(|i| i.smooth_scroll_delta);
                    let command = ctx.input(|i| i.modifiers.command || i.modifiers.ctrl);
                    let pointer = ctx
                        .input(|i| i.pointer.hover_pos())
                        .unwrap_or(self.canvas.center());
                    let pinch = ctx.input(|i| i.zoom_delta());
                    if (pinch - 1.0).abs() > 0.001 {
                        self.zoom_at(pointer, pinch);
                    } else if command && scroll.y != 0.0 {
                        self.zoom_at(pointer, (scroll.y * 0.008).exp());
                    } else {
                        self.pan += scroll;
                    }
                    ctx.set_cursor_icon(if self.tool == Tool::Select && self.parameter_hit(self.world(pointer)).is_some() {
                        egui::CursorIcon::ResizeHorizontal
                    } else { match self.tool {
                        Tool::Hand => egui::CursorIcon::Grab,
                        Tool::Text => egui::CursorIcon::Text,
                        Tool::Select => egui::CursorIcon::Default,
                        _ => egui::CursorIcon::Crosshair,
                    }});
                }

                if ctx.input(|i| i.pointer.any_pressed()) && response.contains_pointer() {
                    self.press_origin = ctx.input(|i| {
                        i.events.iter().find_map(|event| match event {
                            egui::Event::PointerButton {
                                pos, pressed: true, ..
                            } => Some(*pos),
                            _ => None,
                        })
                    });
                }
                if response.drag_started() {
                    if let Some(pos) = ctx
                        .input(|i| i.pointer.press_origin())
                        .or(self.press_origin)
                    {
                        self.begin_drag(ctx, pos);
                    }
                }
                if response.dragged() {
                    if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                        self.update_drag(pos);
                    }
                    ctx.set_cursor_icon(if matches!(self.gesture, Some(Gesture::Pan { .. })) {
                        egui::CursorIcon::Grabbing
                    } else if matches!(self.gesture, Some(Gesture::Parameter { .. })) {
                        egui::CursorIcon::ResizeHorizontal
                    } else {
                        egui::CursorIcon::Crosshair
                    });
                }
                let released_drag = ctx.input(|i| i.pointer.any_released())
                    && self
                        .press_origin
                        .zip(ctx.input(|i| i.pointer.interact_pos()))
                        .is_some_and(|(a, b)| a.distance(b) > 4.0);
                let finished_drag = response.drag_stopped() || released_drag;
                if finished_drag {
                    if self.gesture.is_none() {
                        if let Some(origin) = self.press_origin {
                            self.begin_drag(ctx, origin);
                        }
                    }
                    if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                        self.update_drag(pos);
                    }
                    self.end_drag(ctx);
                }
                if ctx.input(|i| i.pointer.any_released()) {
                    self.press_origin = None;
                }
                if response.double_clicked() && !finished_drag {
                    if let Some(pos) = response.interact_pointer_pos() {
                        if self.tool == Tool::Select && self.transpose_hit(pos).is_some() {
                            self.click(ctx, self.world(pos));
                        } else if let Some((id, Kind::PianoRoll)) = self.instrument_hit(pos) {
                            self.erase_roll(id, pos);
                        } else if let Some((id, param)) = self.parameter_hit(self.world(pos)) {
                            self.begin_inline(id, InlineTarget::Parameter(param));
                        } else if let Some((id, index)) = self.step_hit(pos) {
                            if !self.project.element(id).and_then(Element::module).is_some_and(|m| m.pattern.gate_grid) {
                                self.begin_inline(id, InlineTarget::Step(index));
                            }
                        } else if let Some(id) = self.hit(self.world(pos)) {
                            if matches!(
                                self.project.element(id).map(|e| &e.drawing),
                                Some(
                                    Drawing::Rectangle { .. }
                                        | Drawing::Text { .. }
                                        | Drawing::Arrow { .. }
                                        | Drawing::Line { .. }
                                        | Drawing::Freehand { .. }
                                )
                            ) {
                                self.edit_label(id);
                            }
                        }
                    }
                } else if response.clicked() && !finished_drag {
                    if let Some(pos) = response.interact_pointer_pos() {
                        self.click(ctx, self.world(pos));
                    }
                }
                if response.secondary_clicked() {
                    if let Some(pos) = response.interact_pointer_pos() { ctx.data_mut(|d| d.insert_temp(egui::Id::new("note-menu-origin"), pos)); }
                    if let Some(id) = response.interact_pointer_pos().and_then(|p| self.hit(self.world(p))) {
                        self.selection = [id].into_iter().collect();
                    }
                }
                response.context_menu(|ui| {
                    if let Some(pos) = ctx.data(|d| d.get_temp::<Pos2>(egui::Id::new("note-menu-origin"))) {
                        if let Some((id, Kind::PianoRoll)) = self.instrument_hit(pos) {
                            if ui.button("Delete note").clicked() { self.erase_roll(id, pos); ui.close_menu(); }
                            ui.separator();
                        }
                    }
                    if ui.button("Module settings").clicked() {
                        if let Some(&id) = self.selection.iter().next() {
                            self.inspect(id);
                            self.canvas_label = false;
                        }
                        ui.close_menu();
                    }
                    if self.selection.iter().any(|id| self.project.element(*id).is_some_and(|e| e.group.is_some())) {
                        if ui.button("Collapse / open frame").clicked() {
                            self.toggle_frames();
                            ui.close_menu();
                        }
                        self.save_module_ui(ui);
                    } else if !self.selection.is_empty() && ui.button("Put in a frame").clicked() {
                        self.frame_selection();
                        ui.close_menu();
                    }
                    if ui.button("Duplicate").clicked() {
                        self.copy(ctx, false);
                        self.paste(ctx, None);
                        ui.close_menu();
                    }
                    if ui.button("Delete").clicked() {
                        self.delete();
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Fit drawing").clicked() {
                        self.fit();
                        ui.close_menu();
                    }
                });
                if response.hovered() && self.gesture.is_none() {
                    if let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) {
                        if let Some(id) = self.hit(self.world(pos)) {
                            if let Some(node) = self.graph.nodes.iter().find(|n| n.id == id) {
                                response.clone().on_hover_text(format!(
                                    "{}\nDrag blue values · Shift = fine · double-click a value to type\nDouble-click the body to edit text · right-click for settings",
                                    node.module.kind.name()
                                ));
                            }
                        }
                    }
                }
            });
    }

    fn paint_element(&self, p: &egui::Painter, e: &Element) {
        let selected = self.selection.contains(&e.id);
        let node = self.graph.nodes.iter().find(|n| n.id == e.id);
        if e.group.is_some() {
            self.paint_frame(p, e);
            return;
        }
        let ink = color(e.color);
        match &e.drawing {
            Drawing::Rectangle {
                position,
                size,
                text,
            } => {
                let r = Rect::from_min_size(
                    self.screen(*position),
                    Vec2::new(size[0], size[1]) * self.zoom,
                );
                if !r.expand(180.0 * self.zoom).intersects(self.canvas) {
                    return;
                }
                p.rect_filled(r, 9.0 * self.zoom, BG);
                let stroke = ink;
                rough_rect(p, r, Stroke::new(1.6 * self.zoom.sqrt(), stroke), e.id);
                let compact = e.compact && node.is_some();
                let label = if compact {
                    text.lines().find(|s| !s.trim().is_empty()).unwrap_or("")
                } else {
                    text
                };
                let lines = label.lines().count().max(1);
                let mut font_size = (if compact {
                    24.0
                } else if lines > 1 {
                    30.0
                } else {
                    36.0
                }) * self.zoom;
                let mut label_rect = r.shrink(10.0 * self.zoom);
                if node.is_some_and(|n| n.module.outputs().len() > 1) {
                    label_rect.max.x -= 48.0 * self.zoom;
                }
                let available = label_rect.size().max(Vec2::splat(1.0));
                let mut galley =
                    p.layout(label.to_owned(), sketch_font(font_size), ink, available.x);
                for _ in 0..12 {
                    if galley.size().y <= available.y && galley.size().x <= available.x {
                        break;
                    }
                    let scale = (available.y / galley.size().y)
                        .min(available.x / galley.size().x)
                        .clamp(0.5, 0.9);
                    font_size *= scale;
                    galley = p.layout(label.to_owned(), sketch_font(font_size), ink, available.x);
                }
                let graphical = node.is_some_and(|n| {
                    matches!(
                        n.module.kind,
                        Kind::Steps
                            | Kind::Dc
                            | Kind::Curve
                            | Kind::Modal
                            | Kind::Scope
                            | Kind::Adsr
                            | Kind::Mix
                            | Kind::Keyboard
                            | Kind::PianoRoll
                            | Kind::Pan
                    )
                });
                if self.canvas_label && self.inspector == Some(e.id) {
                    // The text editor paints the label itself while editing.
                } else if node.is_some_and(|n| {
                    matches!(n.module.kind, Kind::Sampler | Kind::Granular)
                        && n.module.data.is_none()
                }) {
                    p.text(
                        r.center_top() + Vec2::new(0.0, 25.0 * self.zoom),
                        Align2::CENTER_TOP,
                        label.lines().next().unwrap_or("SAMPLER"),
                        sketch_font(23.0 * self.zoom),
                        ink,
                    );
                    p.text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        "Drop an audio file here",
                        FontId::proportional(14.0 * self.zoom),
                        MUTED,
                    );
                } else if node.is_some_and(|n| {
                    n.module.data.is_some() || squigs::live_media::is_live(n.module.kind)
                }) {
                    self.paint_media(p, e, r);
                } else if node.is_some_and(|n| n.module.kind == Kind::Tts) {
                    let m = &node.unwrap().module;
                    p.text(
                        r.left_top() + Vec2::new(12.0, 12.0) * self.zoom,
                        Align2::LEFT_TOP,
                        label.lines().next().unwrap_or("TTS"),
                        sketch_font(23.0 * self.zoom),
                        ink,
                    );
                    let status = if m.speech.is_empty() {
                        "Connect text · or edit words"
                    } else if m.speech_pcm.is_some() {
                        "Ready · patch Trigger for one-shots"
                    } else {
                        "Preparing local speech…"
                    };
                    let preview: String = m.speech.chars().take(70).collect();
                    let galley = p.layout(
                        format!("{status}\n{preview}"),
                        FontId::proportional(11.0 * self.zoom),
                        color(PARAMETER),
                        (r.width() - 30.0 * self.zoom).max(1.0),
                    );
                    p.with_clip_rect(r.shrink(8.0 * self.zoom)).galley(
                        r.min + Vec2::new(12.0, 43.0) * self.zoom,
                        galley,
                        color(PARAMETER),
                    );
                } else if graphical {
                    let heading = text
                        .lines()
                        .find_map(|line| line.trim().strip_prefix("LABEL "))
                        .unwrap_or_else(|| label.lines().next().unwrap_or(""));
                    p.text(
                        r.left_top() + Vec2::new(12.0, 12.0) * self.zoom,
                        Align2::LEFT_TOP,
                        heading,
                        sketch_font(20.0 * self.zoom),
                        ink,
                    );
                    if node.is_some_and(|n| {
                        matches!(n.module.kind, Kind::Keyboard | Kind::PianoRoll | Kind::Pan)
                    }) {
                        self.paint_instrument(p, e);
                    } else if node.is_some_and(|n| n.module.kind == Kind::Modal) {
                        self.paint_resonator(p, e);
                    } else if node
                        .is_some_and(|n| matches!(n.module.kind, Kind::Adsr | Kind::Mix | Kind::Dc))
                    {
                        self.paint_visual(p, e);
                    } else {
                        self.paint_pattern(p, e);
                        self.paint_step_rows(p, e);
                    }
                } else {
                    p.with_clip_rect(r.shrink(5.0)).galley(
                        label_rect.center() - galley.size() / 2.0,
                        galley,
                        ink,
                    );
                }
                if let Some(node) = node {
                    self.paint_parameter_notes(p, e, r, text);
                    let kind = node.module.kind;
                    for &output in node.module.outputs() {
                        if let Some(at) = self.project.output_position(e.id, output) {
                            let at = self.screen(at);
                            // Ink ports: a ring on the edge, the name muted beside it.
                            // Piano roll's 32 voice ports are smaller and quieter.
                            let voice = output.voice().is_some();
                            let ring = if voice { 3.0 } else { 4.0 } * self.zoom.sqrt();
                            p.circle_filled(at, ring, BG);
                            p.circle_stroke(
                                at,
                                ring,
                                Stroke::new(1.4, if voice { MUTED } else { color(INK) }),
                            );
                            if kind.outputs().len() > 1 {
                                p.text(
                                    at - Vec2::new(8.0, 0.0) * self.zoom,
                                    Align2::RIGHT_CENTER,
                                    if kind == Kind::Steps
                                        && node.module.pattern.gate_grid
                                        && output == Output::Main
                                    {
                                        "Row 1"
                                    } else {
                                        kind.output_label(output)
                                    },
                                    FontId::proportional(
                                        if voice { 9.5 } else { 10.5 } * self.zoom,
                                    ),
                                    if voice { ink::FAINT } else { MUTED },
                                );
                            }
                        }
                    }
                    if kind.has_input() {
                        p.circle_stroke(
                            r.left_center(),
                            4.0 * self.zoom.sqrt(),
                            Stroke::new(1.0, color(INK)),
                        );
                    }
                }
                if node.is_some() {
                    self.paint_plus(p, e, r);
                }
                if selected {
                    let r = r.expand(7.0);
                    p.rect_stroke(r, 3.0, Stroke::new(1.0, ACCENT), StrokeKind::Outside);
                    for corner in [
                        r.left_top(),
                        r.right_top(),
                        r.left_bottom(),
                        r.right_bottom(),
                    ] {
                        p.rect_filled(
                            Rect::from_center_size(corner, Vec2::splat(6.0)),
                            1.0,
                            ACCENT,
                        );
                    }
                }
            }
            Drawing::Text { position, text } => {
                let font = e.font_size;
                let galley = p.layout_no_wrap(text.clone(), sketch_font(font * self.zoom), ink);
                let r = Rect::from_min_size(self.screen(*position), galley.size());
                if !(self.canvas_label && self.inspector == Some(e.id)) {
                    p.galley(r.min, galley, ink);
                }
                if selected || node.is_some() {
                    p.circle_filled(r.right_center(), 4.0 * self.zoom.sqrt(), color(INK));
                }
                if selected {
                    p.rect_stroke(
                        r.expand(5.0),
                        2.0,
                        Stroke::new(1.0, ACCENT),
                        StrokeKind::Outside,
                    );
                }
            }
            Drawing::Arrow { from, to } => {
                let edge = self.graph.edges.iter().find(|edge| edge.id == e.id);
                let control = to.parameter.is_some();
                let tint = if edge.is_none() && from.attached.is_some() && to.attached.is_some() {
                    Color32::from_rgb(230, 130, 115)
                } else if control {
                    color(CONTROL)
                } else {
                    ink
                };
                let points = self.wire_points(e);
                if edge.is_some() {
                    self.paint_signal(p, from.attached.map(|id| (id, from.output)), &points);
                }
                let stroke = Stroke::new(
                    if selected { 2.2 } else { 1.35 },
                    if selected { ACCENT } else { tint },
                );
                if edge.is_some_and(|edge| edge.stereo) {
                    // One line for each side.
                    for side in [-1.0, 1.0] {
                        let line = beside(&points, side * 2.4 * self.zoom.sqrt());
                        paint_wire_line(p, &line, stroke, control, self.zoom);
                    }
                    paint_wire_head(p, &points, stroke, self.zoom);
                } else {
                    paint_wire(p, &points, stroke, control, self.zoom);
                }
                if e.conversion != squigs::media::Conversion::Direct {
                    p.text(
                        points[points.len() / 2] + Vec2::new(0.0, 14.0 * self.zoom),
                        Align2::CENTER_TOP,
                        e.conversion.label(),
                        FontId::proportional(11.0 * self.zoom),
                        color(PARAMETER),
                    );
                }
                if edge.is_some_and(|edge| {
                    edge.feedback && edge.conversion != squigs::media::Conversion::Media
                }) {
                    let mid = points[points.len() / 2];
                    p.text(
                        mid + Vec2::new(0.0, -13.0 * self.zoom),
                        Align2::CENTER_BOTTOM,
                        "1 sample",
                        FontId::proportional(12.0 * self.zoom),
                        MUTED,
                    );
                }
                if selected {
                    for point in [points[0], points[points.len() - 1]] {
                        p.circle_filled(point, 3.5, ACCENT);
                    }
                    let middle = points[points.len() / 2];
                    p.rect_filled(
                        Rect::from_center_size(middle, Vec2::splat(8.0)),
                        2.0,
                        ACCENT,
                    );
                }
                let _ = to;
            }
            Drawing::Line { from, to } => {
                let (a, b) = (self.screen(*from), self.screen(*to));
                if node.is_some() {
                    p.line_segment([a, b], Stroke::new(9.0, color(MINT).gamma_multiply(0.16)));
                }
                rough_line(
                    p,
                    a,
                    b,
                    Stroke::new(
                        if selected { 2.5 } else { 1.5 },
                        if selected { ACCENT } else { ink },
                    ),
                    e.id,
                );
                self.paint_line_module(p, e, node);
                if let Some(dot) = self.fader_dot(e) {
                    p.circle_filled(dot, 7.0 * self.zoom.sqrt(), color(PARAMETER));
                    p.circle_stroke(dot, 7.0 * self.zoom.sqrt(), Stroke::new(1.4, color(INK)));
                }
            }
            Drawing::Freehand { points } => {
                if points.len() > 1 {
                    if node.is_some() {
                        p.add(egui::Shape::line(
                            points.iter().map(|p| self.screen(*p)).collect(),
                            Stroke::new(9.0, color(MINT).gamma_multiply(0.16)),
                        ));
                    }
                    p.add(egui::Shape::line(
                        points.iter().map(|p| self.screen(*p)).collect(),
                        Stroke::new(
                            if selected { 2.5 } else { 1.7 },
                            if selected { ACCENT } else { ink },
                        ),
                    ));
                    self.paint_line_module(p, e, node);
                }
            }
        }
    }

    /// Ports, parameters and the name of a line that sounds.
    fn paint_line_module(
        &self,
        p: &egui::Painter,
        e: &Element,
        node: Option<&squigs::graph::Node>,
    ) {
        let Some(((position, size), node)) = e.frame().zip(node) else {
            return;
        };
        let r = Rect::from_min_size(self.screen(position), Vec2::from(size) * self.zoom);
        self.paint_parameter_notes(p, e, r, "");
        for &output in node.module.outputs() {
            if let Some(at) = self.project.output_position(e.id, output) {
                let at = self.screen(at);
                p.circle_filled(at, 4.0 * self.zoom.sqrt(), BG);
                p.circle_stroke(at, 4.0 * self.zoom.sqrt(), Stroke::new(1.4, color(INK)));
                if node.module.outputs().len() > 1 {
                    p.text(
                        at + Vec2::new(8.0, 0.0) * self.zoom,
                        Align2::LEFT_CENTER,
                        node.module.kind.output_label(output),
                        FontId::proportional(10.5 * self.zoom),
                        MUTED,
                    );
                }
            }
        }
        if node.module.kind.has_input() {
            p.circle_stroke(
                r.left_center(),
                4.0 * self.zoom.sqrt(),
                Stroke::new(1.0, color(INK)),
            );
        }
        p.text(
            r.left_bottom(),
            Align2::LEFT_TOP,
            e.role().label(),
            sketch_font(15.0 * self.zoom),
            color(MINT),
        );
        self.paint_plus(p, e, r);
    }

    /// The "add a parameter" button above a module, in the Ink look: a thin + in a faint
    /// ring, lilac on hover, a filled lilac − while its menu is open.
    fn paint_plus(&self, p: &egui::Painter, e: &Element, r: Rect) {
        let at = self.plus_position(e).unwrap_or(r.center_top());
        let open = self.parameter_menu == Some(e.id);
        let radius = 8.0 * self.zoom;
        let hot = open
            || self
                .context
                .pointer_hover_pos()
                .is_some_and(|pos| pos.distance(at) <= radius + 2.0 * self.zoom);
        if open {
            p.circle_filled(at, radius, ACCENT);
        } else {
            p.circle_filled(at, radius, BG);
            p.circle_stroke(
                at,
                radius,
                Stroke::new(1.0, if hot { ACCENT } else { ink::GRID }),
            );
        }
        let arm = radius * 0.5;
        let stroke = Stroke::new(
            1.4 * self.zoom.sqrt(),
            if open {
                BG
            } else if hot {
                ACCENT
            } else {
                MUTED
            },
        );
        p.line_segment([at - Vec2::new(arm, 0.0), at + Vec2::new(arm, 0.0)], stroke);
        if !open {
            p.line_segment([at - Vec2::new(0.0, arm), at + Vec2::new(0.0, arm)], stroke);
        }
    }

    fn paint_gesture(&self, p: &egui::Painter) {
        match &self.gesture {
            Some(Gesture::Draw {
                start,
                current,
                points,
                from,
            }) => {
                let a = self.screen(*start);
                let b = self.screen(*current);
                match self.tool {
                    Tool::Rectangle => rough_rect(
                        p,
                        Rect::from_two_pos(a, b),
                        Stroke::new(1.5, color(self.color)),
                        0,
                    ),
                    Tool::Arrow => {
                        let source = Endpoint {
                            output: from.map(|p| p.1).unwrap_or_default(),
                            parameter: None,
                            position: *start,
                            attached: from.map(|p| p.0),
                        };
                        let target = self.target_at(*current);
                        let (a, b) = self.project.arrow_points(&source, &target);
                        draw_arrow(
                            p,
                            self.screen(a),
                            self.screen(b),
                            Stroke::new(1.5, color(self.color)),
                            self.zoom,
                            0,
                        );
                        if let Some(id) = target.attached {
                            let target_rect = target
                                .parameter
                                .and_then(|param| self.chip_rect(id, param))
                                .or_else(|| self.project.element(id).and_then(|e| self.bounds(e)));
                            let module = self.graph.nodes.iter().find(|n| n.id == id);
                            let valid = module.is_some();
                            let tint = if valid {
                                color(MINT)
                            } else {
                                Color32::from_rgb(230, 130, 115)
                            };
                            if let Some(r) = target_rect {
                                p.rect_stroke(
                                    r.expand(4.0),
                                    3.0,
                                    Stroke::new(1.5, tint),
                                    StrokeKind::Outside,
                                );
                            }
                            let label = if valid {
                                format!(
                                    "{} · {}",
                                    module.unwrap().module.kind.name(),
                                    target.parameter.map(|p| p.label()).unwrap_or(
                                        if module.unwrap().module.kind.has_input() {
                                            "Signal input"
                                        } else {
                                            "Mapped parameter · inspect cable"
                                        }
                                    )
                                )
                            } else {
                                "Name this box to give the connection an interpretation".into()
                            };
                            p.text(
                                self.screen(*current) + Vec2::new(15.0, 20.0),
                                Align2::LEFT_TOP,
                                label,
                                FontId::proportional(13.0),
                                tint,
                            );
                        }
                    }
                    Tool::Pencil => {
                        if points.len() > 1 {
                            p.add(egui::Shape::line(
                                points.iter().map(|p| self.screen(*p)).collect(),
                                Stroke::new(1.7, color(self.color)),
                            ));
                        }
                    }
                    Tool::Line => rough_line(p, a, b, Stroke::new(1.5, color(self.color)), 0),
                    Tool::Frame => rough_rect(
                        p,
                        Rect::from_two_pos(a, b),
                        Stroke::new(1.2, color(INK).gamma_multiply(0.6)),
                        0,
                    ),
                    _ => {}
                }
            }
            Some(Gesture::Marquee { start, current, .. }) => {
                let r = Rect::from_two_pos(self.screen(*start), self.screen(*current));
                p.rect_filled(r, 0.0, ACCENT.gamma_multiply(0.1));
                p.rect_stroke(r, 0.0, Stroke::new(1.0, ACCENT), StrokeKind::Outside);
            }
            _ => {}
        }
    }

    fn chip_rect(&self, id: Id, parameter: Param) -> Option<Rect> {
        self.project
            .parameter_bounds(id, parameter)
            .map(|(position, size)| {
                Rect::from_min_size(self.screen(position), Vec2::from(size) * self.zoom)
            })
    }
    fn paint_parameter_notes(&self, p: &egui::Painter, e: &Element, _r: Rect, _text: &str) {
        let Some(m) = e.module() else {
            return;
        };
        let editing = self.parameter_menu == Some(e.id);
        for &param in m.kind.parameters() {
            if let Some(r) = self
                .chip_rect(e.id, param)
                .or_else(|| editing.then(|| self.ghost_rect(e.id, param)).flatten())
            {
                self.paint_chip(p, e, param, r);
            }
        }
    }
    fn paint_chip(&self, p: &egui::Painter, e: &Element, param: Param, r: Rect) {
        let Some(m) = e.module() else {
            return;
        };
        let visible = self.chip_rect(e.id, param).is_some();
        let editing = self.parameter_menu == Some(e.id);
        let connected = self
            .graph
            .edges
            .iter()
            .any(|wire| self.graph.nodes[wire.to].id == e.id && wire.parameter == Some(param));
        let hovered = self
            .context
            .pointer_hover_pos()
            .is_some_and(|pos| r.expand(3.0).contains(pos));
        let z = self.zoom;
        let label = if m.kind == Kind::Clock && param == Param::Frequency {
            "Tempo"
        } else {
            param.label()
        };
        if !visible {
            // A parameter that can be shown: faint, with a plus.
            if hovered {
                p.rect_filled(
                    r,
                    3.0 * z,
                    Color32::from_rgba_unmultiplied(185, 172, 242, 18),
                );
            }
            p.text(
                Pos2::new(r.left() + 2.0 * z, r.center().y),
                Align2::LEFT_CENTER,
                format!("+ {label}"),
                FontId::proportional(11.5 * z),
                MUTED.gamma_multiply(if hovered { 1.0 } else { 0.6 }),
            );
            return;
        }
        if hovered {
            p.rect_filled(
                r.expand2(Vec2::new(3.0 * z, 1.0 * z)),
                3.0 * z,
                Color32::from_rgba_unmultiplied(185, 172, 242, 16),
            );
        }
        let tint = if connected { color(MINT) } else { ACCENT };
        // A thin line along the bottom, filled as far as the value.
        let fraction = parameter_fraction(m.kind, param, param.value(&m)).clamp(0.0, 1.0);
        let thickness = (2.0 * z).max(1.0);
        let track = Rect::from_min_max(
            Pos2::new(r.left(), r.bottom() - thickness - 1.0 * z),
            Pos2::new(r.right(), r.bottom() - 1.0 * z),
        );
        p.rect_filled(track, thickness / 2.0, Color32::from_rgb(44, 46, 56));
        p.rect_filled(
            Rect::from_min_max(
                track.min,
                Pos2::new(track.left() + track.width() * fraction, track.bottom()),
            ),
            thickness / 2.0,
            tint.gamma_multiply(if hovered { 1.0 } else { 0.85 }),
        );
        let y = track.top() - 1.0 * z - 6.5 * z;
        let font = FontId::proportional(11.5 * z);
        p.text(
            Pos2::new(r.left() + 1.0 * z, y),
            Align2::LEFT_CENTER,
            if editing {
                format!("✓ {label}")
            } else {
                label.to_owned()
            },
            font.clone(),
            if hovered { color(INK) } else { MUTED },
        );
        let value = param.format_value(&m);
        p.text(
            Pos2::new(r.right() - 1.0 * z, y),
            Align2::RIGHT_CENTER,
            value,
            font,
            if connected {
                color(MINT)
            } else {
                Color32::from_rgb(227, 228, 236)
            },
        );
        if connected {
            p.circle_filled(r.left_center(), 3.0 * z.sqrt(), color(CONTROL));
        }
    }
    fn annotation_bounds(&self, e: &Element) -> Option<Rect> {
        e.frame()?;
        let m = e.module()?;
        m.kind
            .parameters()
            .iter()
            .filter_map(|&param| self.chip_rect(e.id, param))
            .reduce(|a, b| a.union(b))
    }
    fn parameter_hit(&self, point: Point) -> Option<(Id, Param)> {
        let pos = self.screen(point);
        self.project.elements.iter().rev().find_map(|e| {
            e.frame()?;
            let m = e.module()?;
            m.kind
                .parameters()
                .iter()
                .find(|&&param| {
                    self.chip_rect(e.id, param)
                        .is_some_and(|r| r.expand(3.0).contains(pos))
                })
                .map(|&param| (e.id, param))
        })
    }
    fn target_at(&self, point: Point) -> Endpoint {
        let port = || {
            let port = self.port_at(point, false)?;
            Some((
                port.id,
                match port.side {
                    squigs::frames::Side::Parameter(param) => Some(param),
                    _ => None,
                },
            ))
        };
        let hit = self
            .parameter_hit(point)
            .map(|(id, param)| (id, Some(param)))
            .or_else(port);
        Endpoint {
            output: squigs::parser::Output::Main,
            position: point,
            attached: hit
                .map(|p| p.0)
                .or_else(|| self.rect_hit(point))
                .or_else(|| self.line_hit(point)),
            parameter: hit.and_then(|p| p.1),
        }
    }
    fn source_at(&self, point: Point) -> Option<Id> {
        if let Some(port) = self.port_at(point, true) {
            return Some(port.id);
        }
        self.rect_hit(point).or_else(|| {
            self.hit(point)
                .filter(|id| {
                    self.project
                        .element(*id)
                        .is_some_and(|e| matches!(e.drawing, Drawing::Text { .. }))
                })
                .or_else(|| self.line_hit(point))
        })
    }
    /// The topmost drawn line near a point, whether it sounds or not.
    fn line_hit(&self, point: Point) -> Option<Id> {
        let pos = self.screen(point);
        self.shown()
            .rev()
            .find(|e| match &e.drawing {
                Drawing::Line { from, to } => {
                    distance(pos, self.screen(*from), self.screen(*to)) < 9.0
                }
                Drawing::Freehand { points } => points
                    .windows(2)
                    .any(|ps| distance(pos, self.screen(ps[0]), self.screen(ps[1])) < 9.0),
                _ => false,
            })
            .map(|e| e.id)
    }
    fn fader_dot(&self, e: &Element) -> Option<Pos2> {
        let (a, b) = e.fader_ends()?;
        let m = e.module()?;
        let value = m.value.clamp(0.0, 1.0);
        let (a, b) = (self.screen(a), self.screen(b));
        Some(a + (b - a) * value)
    }
    fn output_hit(&self, pos: Pos2) -> Option<(Id, Output)> {
        self.project.elements.iter().rev().find_map(|e| {
            if matches!(e.drawing, Drawing::Text { .. }) {
                return self
                    .bounds(e)
                    .filter(|r| r.right_center().distance(pos) <= 9.0)
                    .map(|_| (e.id, Output::Main));
            }
            let m = e.module()?;
            m.outputs()
                .iter()
                .find(|&&output| {
                    self.project
                        .output_position(e.id, output)
                        .is_some_and(|p| self.screen(p).distance(pos) <= 9.0)
                })
                .map(|&output| (e.id, output))
        })
    }
    fn wire_points(&self, e: &Element) -> Vec<Pos2> {
        let Drawing::Arrow { from, to } = &e.drawing else {
            return vec![];
        };
        let self_loop = from.attached.is_some() && from.attached == to.attached;
        let bend = if e.bend == 0.0
            && !self_loop
            && self
                .graph
                .edges
                .iter()
                .any(|edge| edge.id == e.id && edge.feedback)
        {
            95.0
        } else {
            e.bend
        };
        let (a, b) = self.project.curved_arrow_points(from, to, bend);
        let a = from
            .attached
            .and_then(|id| self.project.element(id))
            .filter(|e| matches!(e.drawing, Drawing::Text { .. }))
            .and_then(|e| self.bounds(e))
            .map(|r| self.world(r.right_center()))
            .unwrap_or(a);
        wire_curve(
            self.screen(a),
            self.screen(b),
            bend * self.zoom,
            self_loop,
            self.zoom,
        )
    }

    fn bounds(&self, e: &Element) -> Option<Rect> {
        match &e.drawing {
            Drawing::Rectangle { position, size, .. } => Some(Rect::from_min_size(
                self.screen(*position),
                Vec2::new(size[0], size[1]) * self.zoom,
            )),
            Drawing::Text { position, text } => {
                let font = e.font_size;
                // Use font metrics, not character estimates, so selection tracks the actual ink.
                let size = self.text_size(text, font);
                Some(Rect::from_min_size(self.screen(*position), size))
            }
            Drawing::Arrow { from, to } => {
                let _ = (from, to);
                Some(Rect::from_points(&self.wire_points(e)).expand(4.0))
            }
            Drawing::Line { from, to } => {
                Some(Rect::from_two_pos(self.screen(*from), self.screen(*to)).expand(4.0))
            }
            Drawing::Freehand { points } => {
                if points.is_empty() {
                    None
                } else {
                    Some(
                        Rect::from_points(
                            &points.iter().map(|p| self.screen(*p)).collect::<Vec<_>>(),
                        )
                        .expand(4.0),
                    )
                }
            }
        }
    }

    fn text_size(&self, text: &str, font: f32) -> Vec2 {
        // Font layout is available through the current Context during every frame.
        self.context.fonts(|f| {
            f.layout_no_wrap(text.to_owned(), sketch_font(font * self.zoom), color(INK))
                .size()
        })
    }

    fn rect_hit(&self, point: Point) -> Option<Id> {
        self.shown()
            .rev()
            .find(|e| match &e.drawing {
                Drawing::Rectangle { position, size, .. } if e.group.is_none() => {
                    point[0] >= position[0] - 8.0 / self.zoom
                        && point[0] <= position[0] + size[0] + 8.0 / self.zoom
                        && point[1] >= position[1] - 8.0 / self.zoom
                        && point[1] <= position[1] + size[1] + 8.0 / self.zoom
                }
                _ => false,
            })
            .map(|e| e.id)
    }
    fn hit(&self, point: Point) -> Option<Id> {
        let pos = self.screen(point);
        self.shown()
            .rev()
            .find(|e| match &e.drawing {
                Drawing::Arrow { from, to } => {
                    let _ = (from, to);
                    self.wire_points(e)
                        .windows(2)
                        .any(|pair| distance(pos, pair[0], pair[1]) < 9.0)
                }
                Drawing::Line { from, to } => {
                    distance(pos, self.screen(*from), self.screen(*to)) < 9.0
                        || self.annotation_bounds(e).is_some_and(|r| r.contains(pos))
                }
                Drawing::Freehand { points } => {
                    points
                        .windows(2)
                        .any(|ps| distance(pos, self.screen(ps[0]), self.screen(ps[1])) < 9.0)
                        || self.annotation_bounds(e).is_some_and(|r| r.contains(pos))
                }
                Drawing::Rectangle { .. } if e.group.is_some() => self.frame_hit(e, pos),
                _ => {
                    self.bounds(e).is_some_and(|r| r.expand(4.0).contains(pos))
                        || self.annotation_bounds(e).is_some_and(|r| r.contains(pos))
                }
            })
            .map(|e| e.id)
    }

    fn click(&mut self, ctx: &egui::Context, point: Point) {
        if self.tool == Tool::Hand {
            return;
        }
        if let Some(id) = self.plus_hit(point) {
            self.parameter_menu = if self.parameter_menu == Some(id) {
                None
            } else {
                Some(id)
            };
            return;
        }
        if let Some((id, param)) = self.ghost_hit(point) {
            self.toggle_parameter(id, param);
            return;
        }
        self.parameter_menu = None;
        if self.tool == Tool::Select {
            if let Some((id, amount)) = self.transpose_hit(self.screen(point)) {
                self.transpose_roll(id, amount);
                return;
            }
            if let Some((id, kind)) = self.instrument_hit(self.screen(point)) {
                self.close_inspector();
                self.selection = [id].into_iter().collect();
                if kind == Kind::PianoRoll {
                    self.start_roll(ctx, id, self.screen(point));
                    self.end_drag(ctx);
                } else if kind == Kind::Pan {
                    let before = self.project.clone();
                    self.update_visual(id, Param::Pan, self.screen(point));
                    self.history.record(before, &self.project);
                }
                return;
            }
        }
        if self.tool == Tool::Select && self.click_step_rows(self.screen(point)) {
            return;
        }
        if self.tool == Tool::Select {
            if let Some((id, param)) = self.parameter_hit(point) {
                if self
                    .project
                    .element(id)
                    .and_then(Element::module)
                    .is_some_and(|m| m.kind == Kind::Clock && param == Param::Frequency)
                {
                    self.begin_inline(id, InlineTarget::Parameter(param));
                    return;
                }
            }
            if let Some((id, param)) = self.visual_hit(self.screen(point)) {
                let before = self.project.clone();
                self.update_visual(id, param, self.screen(point));
                self.history.record(before, &self.project);
                return;
            }
        }
        let hit = self.hit(point);
        if self.tool == Tool::Select {
            if let Some((id, index)) = self.step_hit(self.screen(point)).filter(|(id, _)| {
                ctx.input(|i| i.modifiers.alt)
                    || self
                        .project
                        .element(*id)
                        .and_then(Element::module)
                        .is_some_and(|m| m.pattern.gate_grid)
            }) {
                let before = self.project.clone();
                if let Some(text) = self.project.element_mut(id).and_then(Element::text_mut) {
                    if let Some(m) = parser::parse(text) {
                        let mut p = (*m.pattern).clone();
                        p.count = m.length.round().clamp(1.0, 32.0) as usize;
                        p.enabled[index] = !p.enabled[index];
                        squigs::sequence::write_pattern(text, &p, "GATES");
                    }
                }
                self.history.record(before, &self.project);
                return;
            }
        }
        if self.tool == Tool::Select {
            if let Some((id, param)) = self.parameter_hit(point) {
                self.selection = [id].into_iter().collect();
                let _ = param;
                return;
            }
        }
        if self.tool == Tool::Text {
            if let Some(id) = self.rect_hit(point).or(hit.filter(|&id| {
                matches!(
                    self.project.element(id).map(|e| &e.drawing),
                    Some(Drawing::Text { .. })
                )
            })) {
                self.edit_label(id);
            } else {
                let before = self.project.clone();
                let id = self.project.add(
                    Drawing::Text {
                        position: point,
                        text: String::new(),
                    },
                    self.color,
                );
                self.history.record(before, &self.project);
                self.edit_label(id);
            }
            self.tool = Tool::Select;
        } else if self.tool == Tool::Select {
            self.close_inspector();
            if !ctx.input(|i| i.modifiers.shift) {
                self.selection.clear();
            }
            if let Some(id) = hit {
                if !self.selection.insert(id) {
                    self.selection.remove(&id);
                }
            }
        }
    }

    fn begin_drag(&mut self, ctx: &egui::Context, pos: Pos2) {
        let point = self.world(pos);
        if self.tool == Tool::Hand || ctx.input(|i| i.pointer.middle_down()) {
            self.gesture = Some(Gesture::Pan {
                start: pos,
                pan: self.pan,
            });
            return;
        }
        if self.tool == Tool::Select {
            if self.transpose_hit(pos).is_some() {
                return;
            }
            let bend = self.selection.iter().find_map(|id| {
                self.project.element(*id).and_then(|e| {
                    if !matches!(e.drawing, Drawing::Arrow { .. }) {
                        return None;
                    }
                    let points = self.wire_points(e);
                    (points[points.len() / 2].distance(pos) < 14.0).then_some(e.id)
                })
            });
            if let Some(id) = bend {
                self.gesture = Some(Gesture::Bend {
                    id,
                    start: point,
                    before: self.project.clone(),
                });
                return;
            }
        }
        if self.plus_hit(point).is_some() || self.ghost_hit(point).is_some() {
            return;
        }
        self.close_inspector();
        if self.tool == Tool::Select {
            let endpoint = self.selection.iter().find_map(|id| {
                let e = self.project.element(*id)?;
                if !matches!(e.drawing, Drawing::Arrow { .. }) {
                    return None;
                }
                let points = self.wire_points(e);
                if points[0].distance(pos) <= 10.0 {
                    Some((*id, true))
                } else if points.last()?.distance(pos) <= 10.0 {
                    Some((*id, false))
                } else {
                    None
                }
            });
            if let Some((id, source)) = endpoint {
                self.gesture = Some(Gesture::Rewire {
                    id,
                    source,
                    before: self.project.clone(),
                });
                return;
            }
            if let Some((id, parameter)) = self.parameter_hit(point) {
                if ctx.input(|i| i.modifiers.command || i.modifiers.ctrl) {
                    self.gesture = Some(Gesture::ParameterMove {
                        id,
                        parameter,
                        start: point,
                        before: self.project.clone(),
                    });
                    return;
                }
                if let Some(module) = self
                    .graph
                    .nodes
                    .iter()
                    .find(|n| n.id == id)
                    .map(|n| &n.module)
                {
                    self.gesture = Some(Gesture::Parameter {
                        id,
                        parameter,
                        previous: pos,
                        value: parameter.value(module),
                        before: self.project.clone(),
                    });
                    return;
                }
            }
            if let Some((id, index)) = self.resonator_hit(pos) {
                let original = self.project.element(id).unwrap().module().unwrap().modes[index];
                self.selection = [id].into_iter().collect();
                self.gesture = Some(Gesture::Resonator {
                    id,
                    index,
                    origin: pos,
                    original,
                    decay: ctx.input(|i| i.modifiers.shift),
                    before: self.project.clone(),
                });
                return;
            }
            if let Some((id, kind)) = self.instrument_hit(pos) {
                self.selection = [id].into_iter().collect();
                match kind {
                    Kind::Keyboard => self.gesture = Some(Gesture::Keys),
                    Kind::PianoRoll => self.start_roll(ctx, id, pos),
                    Kind::Pan => {
                        self.gesture = Some(Gesture::Visual {
                            id,
                            parameter: Param::Pan,
                            before: self.project.clone(),
                        });
                        self.update_visual(id, Param::Pan, pos);
                    }
                    _ => {}
                }
                return;
            }
            if let Some((id, parameter)) = self.visual_hit(pos) {
                self.gesture = Some(Gesture::Visual {
                    id,
                    parameter,
                    before: self.project.clone(),
                });
                self.update_visual(id, parameter, pos);
                return;
            }
            if let Some((id, index)) = self.step_hit(pos) {
                let fill = self
                    .project
                    .element(id)
                    .and_then(Element::module)
                    .filter(|m| m.pattern.gate_grid)
                    .map(|m| !m.pattern.enabled[index]);
                self.gesture = Some(Gesture::Pattern {
                    id,
                    fill,
                    previous: pos,
                    before: self.project.clone(),
                });
                return;
            }
            if let Some(from) = self.output_hit(pos) {
                self.tool = Tool::Arrow;
                self.gesture = Some(Gesture::Draw {
                    start: point,
                    current: point,
                    points: vec![point],
                    from: Some(from),
                });
                return;
            }
            let resize = self.selection.iter().find_map(|id| {
                self.project
                    .element(*id)
                    .filter(|e| matches!(e.drawing, Drawing::Rectangle { .. }))
                    .and_then(|e| {
                        self.bounds(e)
                            .filter(|r| (r.right_bottom() + Vec2::splat(7.0)).distance(pos) < 13.0)
                            .map(|_| e.id)
                    })
            });
            if let Some(id) = resize {
                self.gesture = Some(Gesture::Resize {
                    id,
                    start: point,
                    before: self.project.clone(),
                });
            } else if let Some(id) = self.hit(point) {
                if !self.selection.contains(&id) {
                    if !ctx.input(|i| i.modifiers.shift) {
                        self.selection.clear();
                    }
                    self.selection.insert(id);
                }
                self.gesture = Some(Gesture::Move {
                    start: point,
                    before: self.project.clone(),
                });
            } else {
                self.gesture = Some(Gesture::Marquee {
                    start: point,
                    current: point,
                    additive: ctx.input(|i| i.modifiers.shift),
                });
            }
        } else if self.tool != Tool::Text {
            self.gesture = Some(Gesture::Draw {
                start: point,
                current: point,
                points: vec![point],
                from: self
                    .output_hit(pos)
                    .or_else(|| self.source_at(point).map(|id| (id, Output::Main))),
            });
        }
    }

    fn update_drag(&mut self, pos: Pos2) {
        if matches!(self.gesture, Some(Gesture::Resonator { .. })) {
            self.drag_resonator(pos);
            return;
        }
        if matches!(self.gesture, Some(Gesture::Keys)) {
            return;
        }
        if matches!(self.gesture, Some(Gesture::Roll { .. })) {
            self.drag_roll(pos);
            return;
        }
        let point = self.world(pos);
        let target = self.target_at(point);
        let source_hit = self
            .output_hit(pos)
            .or_else(|| self.source_at(point).map(|id| (id, Output::Main)));
        let source = Endpoint {
            output: source_hit.map(|p| p.1).unwrap_or_default(),
            position: point,
            attached: source_hit.map(|p| p.0),
            parameter: None,
        };
        if let Some(Gesture::Visual { id, parameter, .. }) = &self.gesture {
            let (id, param) = (*id, *parameter);
            let toggle = self
                .project
                .element(id)
                .and_then(|e| match &e.drawing {
                    Drawing::Rectangle { text, .. } => text.lines().next(),
                    _ => None,
                })
                .is_some_and(|s| s.trim().eq_ignore_ascii_case("TOGGLE"));
            if !toggle {
                self.update_visual(id, param, pos);
            }
            return;
        }
        if let Some(Gesture::Parameter {
            id,
            parameter,
            previous,
            value,
            ..
        }) = &mut self.gesture
        {
            let fine = self.context.input(|i| i.modifiers.shift);
            let kind = self
                .project
                .element(*id)
                .and_then(|e| e.module())
                .map(|m| m.kind)
                .unwrap_or(Kind::Osc);
            *value = scrub_for_kind(kind, *parameter, *value, pos.x - previous.x, fine);
            *previous = pos;
            let written = parameter.edit_value(kind, *value);
            if let Some(text) = self.project.element_mut(*id).and_then(Element::text_mut) {
                parameter.write(text, written);
            }
            return;
        }
        if let Some(Gesture::Pattern { id, previous, .. }) = &self.gesture {
            let (id, previous) = (*id, *previous);
            self.draw_pattern(id, previous, pos);
            if let Some(Gesture::Pattern { previous, .. }) = &mut self.gesture {
                *previous = pos;
            }
            return;
        }
        match &mut self.gesture {
            Some(Gesture::ParameterMove {
                id,
                parameter,
                start,
                before,
            }) => {
                let original = before
                    .element(*id)
                    .and_then(|e| e.parameter_offsets.iter().find(|(p, _)| p == parameter))
                    .map(|(_, p)| *p)
                    .unwrap_or([0.0; 2]);
                if let Some(e) = self.project.element_mut(*id) {
                    e.parameter_offsets.retain(|(p, _)| p != parameter);
                    e.parameter_offsets.push((
                        *parameter,
                        [
                            original[0] + point[0] - start[0],
                            original[1] + point[1] - start[1],
                        ],
                    ));
                }
            }
            Some(
                Gesture::Keys
                | Gesture::Roll { .. }
                | Gesture::Parameter { .. }
                | Gesture::Pattern { .. }
                | Gesture::Visual { .. }
                | Gesture::Resonator { .. },
            ) => {}
            Some(Gesture::Rewire {
                id,
                source: is_source,
                ..
            }) => {
                if let Some(e) = self.project.element_mut(*id) {
                    if let Drawing::Arrow { from, to } = &mut e.drawing {
                        if *is_source {
                            *from = source;
                        } else {
                            if to.parameter != target.parameter {
                                e.amount =
                                    target.parameter.map(Param::default_amount).unwrap_or(1.0);
                                e.offset = 0.0;
                                e.mapping = Mapping::Linear;
                            }
                            *to = target;
                        }
                    }
                }
            }
            Some(Gesture::Pan { start, pan }) => self.pan = *pan + (pos - *start),
            Some(Gesture::Move { start, before }) => {
                let delta = [point[0] - start[0], point[1] - start[1]];
                let moving = before.with_contents(&self.selection);
                for e in &mut self.project.elements {
                    if moving.contains(&e.id) {
                        if let Some(original) = before.element(e.id) {
                            *e = original.clone();
                            e.translate(delta);
                        }
                    }
                }
            }
            Some(Gesture::Bend { id, start, before }) => {
                if let Some(original) = before.element(*id) {
                    if let Drawing::Arrow { from, to } = &original.drawing {
                        let (a, b) = before.arrow_points(from, to);
                        let d = Vec2::new(b[0] - a[0], b[1] - a[1]).normalized();
                        let n = Vec2::new(-d.y, d.x);
                        let amount =
                            Vec2::new(point[0] - start[0], point[1] - start[1]).dot(n) / 0.75;
                        if let Some(e) = self.project.element_mut(*id) {
                            e.bend = (original.bend + amount).clamp(-2000.0, 2000.0);
                        }
                    }
                }
            }
            Some(Gesture::Resize { id, start, before }) => {
                if let Some(Element {
                    drawing: Drawing::Rectangle { size: original, .. },
                    ..
                }) = before.element(*id)
                {
                    let minimum = if before
                        .element(*id)
                        .and_then(Element::module)
                        .is_some_and(|m| m.kind == Kind::PianoRoll)
                    {
                        [650., 370.]
                    } else {
                        [70., 55.]
                    };
                    if let Some(Element {
                        drawing: Drawing::Rectangle { size, .. },
                        ..
                    }) = self.project.element_mut(*id)
                    {
                        *size = [
                            (original[0] + point[0] - start[0]).max(minimum[0]),
                            (original[1] + point[1] - start[1]).max(minimum[1]),
                        ];
                    }
                }
            }
            Some(Gesture::Draw {
                current, points, ..
            }) => {
                *current = point;
                if points
                    .last()
                    .is_none_or(|p| (p[0] - point[0]).hypot(p[1] - point[1]) > 1.5 / self.zoom)
                    && points.len() < 50000
                {
                    points.push(point);
                }
            }
            Some(Gesture::Marquee { current, .. }) => *current = point,
            None => {}
        }
    }

    fn end_drag(&mut self, _ctx: &egui::Context) {
        match self.gesture.take() {
            Some(Gesture::Rewire { id, before, .. }) => {
                squigs::graph::interpret_new_connection(&mut self.project, id);
                self.history.record(before, &self.project);
            }
            Some(
                Gesture::Move { before, .. }
                | Gesture::Roll { before, .. }
                | Gesture::Visual { before, .. }
                | Gesture::Resonator { before, .. }
                | Gesture::ParameterMove { before, .. }
                | Gesture::Parameter { before, .. }
                | Gesture::Pattern { before, .. }
                | Gesture::Resize { before, .. }
                | Gesture::Bend { before, .. },
            ) => {
                self.project.update_frames();
                self.history.record(before, &self.project);
            }
            Some(Gesture::Marquee {
                start,
                current,
                additive,
            }) => {
                if !additive {
                    self.selection.clear();
                }
                let rect = Rect::from_two_pos(self.screen(start), self.screen(current));
                let ids: Vec<_> = self
                    .shown()
                    .filter(|e| self.bounds(e).is_some_and(|r| rect.contains_rect(r)))
                    .map(|e| e.id)
                    .collect();
                self.selection.extend(ids);
            }
            Some(Gesture::Draw {
                start,
                current,
                points,
                from,
            }) => {
                if (start[0] - current[0]).hypot(start[1] - current[1]) < 3.0
                    && self.tool != Tool::Pencil
                {
                    return;
                }
                if self.tool == Tool::Frame {
                    let before = self.project.clone();
                    let position = [start[0].min(current[0]), start[1].min(current[1])];
                    let size = [
                        (start[0] - current[0]).abs().max(100.0),
                        (start[1] - current[1]).abs().max(80.0),
                    ];
                    let id = self.project.add_frame(position, size, "FRAME");
                    self.history.record(before, &self.project);
                    self.selection = [id].into();
                    self.tool = Tool::Select;
                    self.edit_label(id);
                    return;
                }
                let drawing = match self.tool {
                    Tool::Rectangle => Drawing::Rectangle {
                        position: [start[0].min(current[0]), start[1].min(current[1])],
                        size: [
                            (start[0] - current[0]).abs().max(100.0),
                            (start[1] - current[1]).abs().max(80.0),
                        ],
                        text: String::new(),
                    },
                    Tool::Arrow => Drawing::Arrow {
                        from: Endpoint {
                            output: from.map(|p| p.1).unwrap_or_default(),
                            parameter: None,
                            position: start,
                            attached: from.map(|p| p.0),
                        },
                        to: self.target_at(current),
                    },
                    Tool::Line => Drawing::Line {
                        from: start,
                        to: current,
                    },
                    Tool::Pencil => Drawing::Freehand { points },
                    _ => return,
                };
                let amount = match &drawing {
                    Drawing::Arrow { to, .. } => {
                        to.parameter.map(Param::default_amount).unwrap_or(1.0)
                    }
                    _ => 1.0,
                };
                let pitch = if let Drawing::Arrow { from, to } = &drawing {
                    from.output == Output::Main
                        && matches!(to.parameter, Some(Param::Frequency | Param::Cutoff))
                        && from
                            .attached
                            .and_then(|id| self.graph.nodes.iter().find(|n| n.id == id))
                            .is_some_and(|n| {
                                matches!(n.module.kind, Kind::Steps | Kind::Curve | Kind::Quantizer)
                                    && n.module.pattern.mode != squigs::sequence::ValueMode::Raw
                            })
                } else {
                    false
                };
                let before = self.project.clone();
                let id = self.project.add(drawing, self.color);
                self.project.element_mut(id).unwrap().amount = if pitch { 1.0 } else { amount };
                if pitch {
                    self.project.element_mut(id).unwrap().mapping = Mapping::Replace;
                }
                if self.tool == Tool::Arrow {
                    squigs::graph::interpret_new_connection(&mut self.project, id);
                }
                if self.tool == Tool::Rectangle {
                    self.project.element_mut(id).unwrap().compact = true;
                    self.project.element_mut(id).unwrap().exposed = Some(vec![]);
                }
                self.history.record(before, &self.project);
                self.selection.clear();
                self.selection.insert(id);
                if self.tool == Tool::Rectangle {
                    self.tool = Tool::Select;
                    self.edit_label(id);
                }
            }
            _ => {}
        }
    }

    fn zoom_at(&mut self, anchor: Pos2, factor: f32) {
        let world = self.world(anchor);
        self.zoom = (self.zoom * factor).clamp(0.2, 3.0);
        self.pan = anchor - self.canvas.min - Vec2::new(world[0], world[1]) * self.zoom;
    }
    fn fit(&mut self) {
        if self.canvas.width() < 10.0 {
            return;
        }
        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
        let mut bounds = Rect::NOTHING;
        for e in self.shown() {
            if let Some(r) = self.bounds(e) {
                bounds = bounds.union(r);
                if let Some(notes) = self.annotation_bounds(e) {
                    bounds = bounds.union(notes);
                }
            }
        }
        if !bounds.is_finite() || bounds.width() < 1.0 {
            self.pan = Vec2::new(120.0, 150.0);
            return;
        }
        let world_center = bounds.center() - self.canvas.min;
        self.zoom = ((self.canvas.width() - 160.0) / bounds.width())
            .min((self.canvas.height() - 200.0) / bounds.height())
            .clamp(0.2, 1.15);
        self.pan = self.canvas.size() * 0.5 + Vec2::new(0.0, 30.0) - world_center * self.zoom;
    }

    fn delete(&mut self) {
        self.close_inspector();
        let before = self.project.clone();
        self.selection = self.project.with_contents(&self.selection);
        self.project.elements.retain(|e| {
            !self.selection.contains(&e.id)
                && match &e.drawing {
                    Drawing::Arrow { from, to } => {
                        !from.attached.is_some_and(|id| self.selection.contains(&id))
                            && !to.attached.is_some_and(|id| self.selection.contains(&id))
                    }
                    _ => true,
                }
        });
        self.history.record(before, &self.project);
        self.selection.clear();
    }
    fn undo(&mut self) {
        self.close_inspector();
        self.gesture = None;
        self.history.undo(&mut self.project);
        self.selection.clear();
    }
    fn redo(&mut self) {
        self.close_inspector();
        self.gesture = None;
        self.history.redo(&mut self.project);
        self.selection.clear();
    }
    fn copy(&mut self, ctx: &egui::Context, cut: bool) {
        let mut clip = Project::empty();
        let copied = self.project.with_contents(&self.selection);
        clip.elements = self
            .project
            .elements
            .iter()
            .filter(|e| {
                copied.contains(&e.id)
                    || match &e.drawing {
                        Drawing::Arrow { from, to } => {
                            from.attached.is_some_and(|id| copied.contains(&id))
                                && to.attached.is_some_and(|id| copied.contains(&id))
                        }
                        _ => false,
                    }
            })
            .cloned()
            .collect();
        if clip.elements.is_empty() {
            return;
        }
        clip.next_id = self.project.next_id;
        for e in &mut clip.elements {
            if let Drawing::Arrow { from, to } = &mut e.drawing {
                let (a, b) = self.project.arrow_points(from, to);
                if !from.attached.is_some_and(|id| copied.contains(&id)) {
                    from.attached = None;
                    from.position = a;
                }
                if !to.attached.is_some_and(|id| copied.contains(&id)) {
                    to.attached = None;
                    to.position = b;
                }
            }
        }
        if let Ok(json) = serde_json::to_string(&clip) {
            ctx.copy_text(format!("squigs-clipboard:{json}"));
        }
        self.clipboard = Some(clip);
        if cut {
            self.delete();
        }
    }
    fn paste(&mut self, ctx: &egui::Context, text: Option<&str>) {
        self.close_inspector();
        let external = text
            .and_then(|s| {
                s.strip_prefix("squigs-clipboard:")
                    // Copied by a build from before the rename.
                    .or_else(|| s.strip_prefix("exaclibre-clipboard:"))
            })
            .and_then(|s| project::decode(s).ok());
        let clip = if let Some(p) = external {
            Some(p)
        } else if text.is_none() {
            self.clipboard.clone()
        } else {
            None
        };
        let before = self.project.clone();
        self.selection.clear();
        if let Some(mut clip) = clip {
            let ids = self.project.merge(clip.clone(), [28.0, 28.0]);
            self.selection.extend(ids);
            // Pasting again moves on from here.
            clip.elements
                .iter_mut()
                .for_each(|e| e.translate([28.0, 28.0]));
            self.clipboard = Some(clip);
        } else if let Some(text) = text.filter(|s| !s.is_empty() && s.len() <= 10000) {
            let position = self.world(
                ctx.input(|i| i.pointer.hover_pos())
                    .filter(|p| self.canvas.contains(*p))
                    .unwrap_or(self.canvas.center()),
            );
            let id = self.project.add(
                Drawing::Text {
                    position,
                    text: text.into(),
                },
                self.color,
            );
            self.selection.insert(id);
        }
        self.history.record(before, &self.project);
    }

    fn keyboard(&mut self, ctx: &egui::Context) {
        let typing = ctx.wants_keyboard_input();
        let toggle = ctx.input_mut(|i| {
            if typing{return false;}
            let toggle = i.events.iter().any(|event| matches!(event, egui::Event::Key {
                key: Key::Space, pressed: true, repeat: false, modifiers, ..
            } if modifiers.is_none()));
            let space = i.events.iter().any(|event| matches!(event, egui::Event::Key {
                key: Key::Space, pressed: true, modifiers, ..
            } if modifiers.is_none()));
            if space {
                i.events.retain(|event| !matches!(event, egui::Event::Key { key: Key::Space, modifiers, .. } if modifiers.is_none())
                    && !matches!(event, egui::Event::Text(text) if text == " "));
            }
            toggle
        });
        if toggle {
            self.toggle_playback(ctx);
        }
        if self.confirm.is_some() || !self.recovered.is_empty() {
            return;
        }
        if self.inline_edit.is_some()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape))
        {
            self.inline_edit = None;
            return;
        }
        let typing = ctx.wants_keyboard_input();
        let command = egui::Modifiers::COMMAND;
        let shift_command = egui::Modifiers {
            shift: true,
            ..command
        };
        if ctx.input_mut(|i| i.consume_key(shift_command, Key::S)) {
            self.save(ctx, true);
        } else if ctx.input_mut(|i| i.consume_key(command, Key::S)) {
            self.save(ctx, false);
        }
        if ctx.input_mut(|i| i.consume_key(command, Key::O)) {
            self.request(PendingAction::Open);
        }
        if ctx.input_mut(|i| i.consume_key(command, Key::N)) {
            self.request(PendingAction::New);
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape)) {
            if let Some(
                Gesture::Move { before, .. }
                | Gesture::Roll { before, .. }
                | Gesture::Visual { before, .. }
                | Gesture::Resonator { before, .. }
                | Gesture::ParameterMove { before, .. }
                | Gesture::Parameter { before, .. }
                | Gesture::Pattern { before, .. }
                | Gesture::Rewire { before, .. }
                | Gesture::Resize { before, .. }
                | Gesture::Bend { before, .. },
            ) = self.gesture.take()
            {
                self.project = before;
            }
            self.close_inspector();
            self.press_origin = None;
            self.selection.clear();
            self.tool = Tool::Select;
            self.help = false;
            self.parameter_menu = None;
        }
        if typing {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(shift_command, Key::Z) || i.consume_key(command, Key::Y))
        {
            self.redo();
        } else if ctx.input_mut(|i| i.consume_key(command, Key::Z)) {
            self.undo();
        }
        if ctx.input_mut(|i| i.consume_key(command, Key::A)) {
            self.selection = self.project.elements.iter().map(|e| e.id).collect();
        }
        if ctx.input_mut(|i| i.consume_key(command, Key::D)) {
            self.copy(ctx, false);
            self.paste(ctx, None);
        }
        let events = ctx.input(|i| i.events.clone());
        for event in events {
            match event {
                egui::Event::Copy => self.copy(ctx, false),
                egui::Event::Cut => self.copy(ctx, true),
                egui::Event::Paste(text) => self.paste(ctx, Some(&text)),
                _ => {}
            }
        }
        if ctx.input(|i| i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace)) {
            self.delete();
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, Key::Num1)) {
            self.fit();
        }
        if self.inspector.is_none()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter))
        {
            if let Some(&id) = self.selection.iter().next() {
                self.edit_label(id);
            }
        }
        if ctx.input_mut(|i| i.consume_key(command, Key::G)) {
            self.frame_selection();
        }
        if self.selected_keyboard().is_none()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::C))
        {
            self.toggle_frames();
        }
        if self.selected_keyboard().is_none()
            && !ctx.input(|i| i.modifiers.command || i.modifiers.ctrl || i.modifiers.alt)
        {
            for (key, tool) in [
                (Key::V, Tool::Select),
                (Key::Num1, Tool::Select),
                (Key::H, Tool::Hand),
                (Key::Num2, Tool::Hand),
                (Key::R, Tool::Rectangle),
                (Key::Num3, Tool::Rectangle),
                (Key::A, Tool::Arrow),
                (Key::Num4, Tool::Arrow),
                (Key::T, Tool::Text),
                (Key::Num5, Tool::Text),
                (Key::P, Tool::Pencil),
                (Key::Num6, Tool::Pencil),
                (Key::L, Tool::Line),
                (Key::Num7, Tool::Line),
                (Key::F, Tool::Frame),
                (Key::Num8, Tool::Frame),
            ] {
                if ctx.input(|i| i.key_pressed(key)) {
                    self.close_inspector();
                    self.tool = tool;
                }
            }
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::F1)) {
            self.help = !self.help;
        }
    }

    fn visual_rect(&self, id: Id) -> Option<Rect> {
        let e = self.project.element(id)?;
        let m = e.module()?;
        if e.is_line() || !matches!(m.kind, Kind::Adsr | Kind::Mix | Kind::Dc) {
            return None;
        }
        let r = self.bounds(e)?;
        // ADSR keeps two lines under the shape for its four values.
        let bottom = if m.kind == Kind::Adsr { 34.0 } else { 23.0 };
        Some(Rect::from_min_max(
            r.min + Vec2::new(12.0, 32.0) * self.zoom,
            r.max - Vec2::new(12.0, bottom) * self.zoom,
        ))
    }
    fn envelope_handles(&self, r: Rect, m: &parser::Module) -> [(Param, Pos2); 4] {
        let time = |v: f32| ((v.max(0.001) / 0.001).ln() / 10000.0_f32.ln()).clamp(0.0, 1.0);
        [
            (
                Param::Attack,
                Pos2::new(r.left() + r.width() * 0.25 * time(m.attack), r.top()),
            ),
            (
                Param::Decay,
                Pos2::new(
                    r.left() + r.width() * (0.25 + 0.25 * time(m.decay)),
                    r.bottom() - r.height() * m.sustain,
                ),
            ),
            (
                Param::Sustain,
                Pos2::new(
                    r.left() + r.width() * 0.64,
                    r.bottom() - r.height() * m.sustain,
                ),
            ),
            (
                Param::Release,
                Pos2::new(
                    r.left() + r.width() * (0.75 + 0.25 * time(m.release)),
                    r.bottom(),
                ),
            ),
        ]
    }
    fn visual_hit(&self, pos: Pos2) -> Option<(Id, Param)> {
        self.shown().rev().find_map(|e| {
            let m = e.module()?;
            if let Some(dot) = self.fader_dot(e) {
                return (dot.distance(pos) < 13.0).then_some((e.id, Param::Value));
            }
            let r = self.visual_rect(e.id)?;
            if r.height() < 8.0 || !r.expand(8.0).contains(pos) {
                return None;
            }
            if m.kind == Kind::Dc {
                return Some((e.id, Param::Value));
            }
            if m.kind == Kind::Mix {
                let i = (((pos.x - r.left()) / r.width() * 4.0) as usize).min(3);
                Some((
                    e.id,
                    [Param::LevelA, Param::LevelB, Param::LevelC, Param::LevelD][i],
                ))
            } else {
                self.envelope_handles(r, &m)
                    .into_iter()
                    .min_by(|a, b| a.1.distance(pos).total_cmp(&b.1.distance(pos)))
                    .map(|(param, _)| (e.id, param))
            }
        })
    }
    fn update_visual(&mut self, id: Id, param: Param, pos: Pos2) {
        if param == Param::Pan {
            if let Some(r) = self.instrument_rect(id) {
                let value = ((pos.x - r.left()) / r.width() * 2. - 1.).clamp(-1., 1.);
                if let Some(text) = self.project.element_mut(id).and_then(Element::text_mut) {
                    param.write(text, value);
                }
            }
            return;
        }
        let point = self.world(pos);
        if let Some(e) = self.project.element_mut(id) {
            if let Some((a, b)) = e.fader_ends() {
                let (a, b) = (Vec2::from(a), Vec2::from(b));
                let along = (Vec2::from(point) - a).dot(b - a) / (b - a).length_sq().max(0.001);
                if let Some(text) = e.text_mut() {
                    param.write(text, along.clamp(0.0, 1.0));
                }
                return;
            }
        }
        let Some(r) = self.visual_rect(id) else {
            return;
        };
        if r.height() < 8.0 {
            return;
        }
        let Some(text) = self.project.element_mut(id).and_then(Element::text_mut) else {
            return;
        };
        let Some(m) = parser::parse(text) else {
            return;
        };
        let y = ((r.bottom() - pos.y) / r.height()).clamp(0.0, 1.0);
        if m.kind == Kind::Dc {
            let toggle = text
                .lines()
                .next()
                .is_some_and(|s| s.trim().eq_ignore_ascii_case("TOGGLE"));
            param.write(
                text,
                if toggle {
                    if m.value >= 0.5 {
                        0.0
                    } else {
                        1.0
                    }
                } else {
                    y
                },
            );
            return;
        }
        if m.kind == Kind::Mix {
            param.write(text, y * 4.0 - 2.0);
            return;
        }
        let x = ((pos.x - r.left()) / r.width()).clamp(0.0, 1.0);
        let frac = match param {
            Param::Attack => x / 0.25,
            Param::Decay => (x - 0.25) / 0.25,
            Param::Release => (x - 0.75) / 0.25,
            _ => 0.0,
        }
        .clamp(0.0, 1.0);
        if param == Param::Sustain {
            param.write(text, y);
        } else {
            param.write(text, 0.001 * 10000.0_f32.powf(frac));
        }
        if param == Param::Decay {
            Param::Sustain.write(text, y);
        }
    }
    fn paint_visual(&self, p: &egui::Painter, e: &Element) {
        let Some(m) = e.module() else {
            return;
        };
        let Some(r) = self.visual_rect(e.id) else {
            return;
        };
        if r.height() < 8.0 || r.width() < 8.0 {
            return;
        }
        let p = p.with_clip_rect(self.bounds(e).unwrap().shrink(4.0 * self.zoom));
        if m.kind == Kind::Dc {
            self.paint_control(&p, e, r, m.value);
            return;
        }
        if m.kind == Kind::Mix {
            // Four thin faders: a dotted track, a tick at 1.0, a mint stem from 0 to the level.
            for (i, param) in [Param::LevelA, Param::LevelB, Param::LevelC, Param::LevelD]
                .into_iter()
                .enumerate()
            {
                let x = r.left() + r.width() * (i as f32 + 0.5) / 4.0;
                let value = param.value(&m);
                let y = r.bottom() - (value.clamp(-2.0, 2.0) + 2.0) / 4.0 * r.height();
                ink::dotted(
                    &p,
                    Pos2::new(x, r.top()),
                    Pos2::new(x, r.bottom()),
                    self.zoom,
                );
                let unity = r.bottom() - r.height() * 0.75;
                p.line_segment(
                    [
                        Pos2::new(x - 5.0 * self.zoom, unity),
                        Pos2::new(x + 5.0 * self.zoom, unity),
                    ],
                    Stroke::new(1.0, ink::FAINT),
                );
                p.line_segment(
                    [Pos2::new(x, r.center().y), Pos2::new(x, y)],
                    Stroke::new(1.8 * self.zoom.sqrt(), color(MINT)),
                );
                p.circle_filled(Pos2::new(x, y), 4.5 * self.zoom, color(MINT));
                p.text(
                    Pos2::new(x, r.bottom() + 6.0 * self.zoom),
                    Align2::CENTER_TOP,
                    format!("{} {value:.2}", ["A", "B", "C", "D"][i]),
                    FontId::proportional(10.0 * self.zoom),
                    color(INK),
                );
            }
        } else {
            // The shape in mint with lilac handles; each stage's letter and value in its own
            // column underneath, so they never run into each other.
            ink::dotted_grid(&p, r, 4, 2, self.zoom);
            p.line_segment(
                [r.left_bottom(), r.right_bottom()],
                Stroke::new(1.0, ink::GRID),
            );
            let handles = self.envelope_handles(r, &m);
            let mut points = vec![r.left_bottom()];
            points.extend(handles.iter().map(|(_, point)| *point));
            p.add(egui::Shape::line(
                points,
                Stroke::new(1.9 * self.zoom.sqrt(), color(MINT)),
            ));
            for (i, (param, at)) in handles.into_iter().enumerate() {
                if i < 3 {
                    p.circle_filled(at, 4.0 * self.zoom, BG);
                    p.circle_stroke(at, 4.0 * self.zoom, Stroke::new(1.8, ACCENT));
                }
                let x = r.left() + r.width() * i as f32 / 4.0;
                p.text(
                    Pos2::new(x, r.bottom() + 5.0 * self.zoom),
                    Align2::LEFT_TOP,
                    ["A", "D", "S", "R"][i],
                    FontId::proportional(9.0 * self.zoom),
                    MUTED,
                );
                // Shorten to fit the column: "150.0 ms" → "150 ms" → "150".
                let font = FontId::proportional(10.5 * self.zoom);
                let room = r.width() / 4.0 - 3.0 * self.zoom;
                let full = param.format_value(&m).replace(".0 ", " ");
                let short = full.split(' ').next().unwrap_or("").to_owned();
                let text = if p
                    .layout_no_wrap(full.clone(), font.clone(), color(INK))
                    .size()
                    .x
                    <= room
                {
                    full
                } else {
                    short
                };
                p.text(
                    Pos2::new(x, r.bottom() + 16.0 * self.zoom),
                    Align2::LEFT_TOP,
                    text,
                    font,
                    color(INK),
                );
            }
        }
    }
    fn pattern_rect(&self, id: Id) -> Option<Rect> {
        let e = self.project.element(id)?;
        let Drawing::Rectangle { text, .. } = &e.drawing else {
            return None;
        };
        let m = parser::parse(text)?;
        if !matches!(m.kind, Kind::Steps | Kind::Curve | Kind::Scope) {
            return None;
        }
        let r = self.bounds(e)?;
        if m.kind == Kind::Steps {
            return Some(Rect::from_min_size(
                r.min + Vec2::new(12.0, 34.0) * self.zoom,
                Vec2::new(
                    (r.width() - 70.0 * self.zoom).max(1.0),
                    m.step_first_height(r.height() / self.zoom) * self.zoom,
                ),
            ));
        }
        Some(Rect::from_min_max(
            r.min + Vec2::new(12.0, 34.0) * self.zoom,
            r.max - Vec2::new(if m.kind == Kind::Scope { 12.0 } else { 58.0 }, 16.0) * self.zoom,
        ))
    }
    /// The part of a Steps pattern the values span: the bottom strip holds the note names.
    fn step_values(&self, r: Rect) -> Rect {
        Rect::from_min_max(
            r.min,
            Pos2::new(
                r.right(),
                (r.bottom() - 18.0 * self.zoom).max(r.top() + 4.0),
            ),
        )
    }
    fn gate_cell(r: Rect, count: usize, i: usize) -> Rect {
        Rect::from_min_size(
            r.min + Vec2::new(r.width() * i as f32 / count as f32, 0.0),
            Vec2::new(r.width() / count as f32, r.height()),
        )
        .shrink(2.0)
    }
    fn step_hit(&self, pos: Pos2) -> Option<(Id, usize)> {
        self.shown().rev().find_map(|e| {
            let Drawing::Rectangle { text, .. } = &e.drawing else {
                return None;
            };
            let m = parser::parse(text)?;
            if !matches!(m.kind, Kind::Steps | Kind::Curve) {
                return None;
            }
            let r = self.pattern_rect(e.id)?;
            if !r.contains(pos) {
                return None;
            }
            let count = if m.kind == Kind::Steps {
                m.length.round().clamp(1.0, 32.0) as usize
            } else {
                m.pattern.count
            };
            if m.pattern.gate_grid {
                return (0..count)
                    .find(|&i| Self::gate_cell(r, count, i).contains(pos))
                    .map(|i| (e.id, i));
            }
            Some((
                e.id,
                (((pos.x - r.left()) / r.width() * count as f32) as usize).min(count - 1),
            ))
        })
    }
    fn paint_pattern(&self, p: &egui::Painter, e: &Element) {
        let Drawing::Rectangle { text, .. } = &e.drawing else {
            return;
        };
        let Some(m) = parser::parse(text) else {
            return;
        };
        let Some(r) = self.pattern_rect(e.id) else {
            return;
        };
        let monitor = self.audio.as_ref().and_then(|a| a.monitor(e.id));
        if m.kind == Kind::Scope {
            if let Some(monitor) = monitor {
                paint_scope(p, r, &monitor);
            } else {
                p.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    "Patch a signal here",
                    FontId::proportional(12.0 * self.zoom),
                    MUTED,
                );
            }
            return;
        }
        let (low, high) = pattern_range(m.pattern.mode);
        let y = |v: f32| r.bottom() - (v - low) / (high - low) * r.height();
        let count = if m.kind == Kind::Steps {
            m.length.round().clamp(1.0, 32.0) as usize
        } else {
            m.pattern.count
        };
        let phase = monitor
            .as_ref()
            .map(|m| m.value(Output::Phase))
            .unwrap_or(0.0);
        if m.kind == Kind::Steps && m.pattern.gate_grid {
            for i in 0..count {
                let now = self.playing && (phase * count as f32).floor() as usize == i;
                ink::cell(
                    p,
                    Self::gate_cell(r, count, i),
                    m.pattern.enabled[i],
                    now,
                    i + 1,
                    self.zoom,
                );
            }
        } else if m.kind == Kind::Steps {
            // Lollipops: a stem from the baseline up to the value, the note under it.
            let v = self.step_values(r);
            let value_y = |value: f32| v.bottom() - (value - low) / (high - low) * v.height();
            p.line_segment(
                [v.left_bottom(), v.right_bottom()],
                Stroke::new(1.0, ink::GRID),
            );
            let width = r.width() / count as f32;
            let dot = (4.5 * self.zoom).min(width * 0.3).max(1.5);
            for i in 0..count {
                let x = r.left() + width * (i as f32 + 0.5);
                let now = self.playing && (phase * count as f32).floor() as usize == i;
                let on = m.pattern.enabled[i];
                if on {
                    let tint = if now { ACCENT } else { color(MINT) };
                    let top = Pos2::new(x, value_y(m.pattern.values[i]).clamp(v.top(), v.bottom()));
                    p.line_segment(
                        [Pos2::new(x, v.bottom()), top],
                        Stroke::new(1.8 * self.zoom.sqrt(), tint),
                    );
                    p.circle_filled(top, dot, tint);
                } else {
                    p.circle_stroke(
                        Pos2::new(x, v.bottom()),
                        dot * 0.7,
                        Stroke::new(1.0, ink::FAINT),
                    );
                }
                let label = if !on {
                    "—".into()
                } else if m.pattern.mode == squigs::sequence::ValueMode::Notes {
                    squigs::sequence::note_name(m.pattern.values[i])
                } else {
                    format!("{:.1}", m.pattern.values[i])
                };
                p.text(
                    Pos2::new(x, r.bottom()),
                    Align2::CENTER_BOTTOM,
                    label,
                    FontId::proportional((10.0 * self.zoom).max(5.0)),
                    if now {
                        ACCENT
                    } else if on {
                        color(INK)
                    } else {
                        ink::FAINT
                    },
                );
            }
        } else {
            ink::dotted_grid(p, r, 8, 4, self.zoom);
            let points = (0..=count)
                .map(|i| {
                    Pos2::new(
                        r.left() + r.width() * i as f32 / count as f32,
                        y(m.pattern.values[i % count]).clamp(r.top(), r.bottom()),
                    )
                })
                .collect();
            p.add(egui::Shape::line(
                points,
                Stroke::new(1.9 * self.zoom.sqrt(), color(MINT)),
            ));
            if self.playing {
                let x = r.left() + phase * r.width();
                p.extend(egui::Shape::dashed_line(
                    &[Pos2::new(x, r.top()), Pos2::new(x, r.bottom())],
                    Stroke::new(1.0, ACCENT),
                    2.0 * self.zoom,
                    3.0 * self.zoom,
                ));
                let at = phase * count as f32;
                let i = (at.floor() as usize).min(count - 1);
                let value = m.pattern.values[i]
                    + (m.pattern.values[(i + 1) % count] - m.pattern.values[i]) * at.fract();
                p.circle_filled(
                    Pos2::new(x, y(value).clamp(r.top(), r.bottom())),
                    4.5 * self.zoom,
                    ACCENT,
                );
            }
        }
        let status = if self.graph.edges.iter().any(|edge| {
            self.graph.nodes[edge.to].id == e.id && edge.parameter == Some(Param::Position)
        }) {
            "position driven"
        } else if self.graph.edges.iter().any(|edge| {
            self.graph.nodes[edge.to].id == e.id && edge.parameter == Some(Param::ClockInput)
        }) {
            "external clock"
        } else {
            if m.kind == Kind::Curve {
                "Draw here · patch output to any blue parameter"
            } else {
                "Click / drag boxes · internal clock"
            }
        };
        p.text(
            if m.kind == Kind::Steps {
                self.bounds(e).unwrap().left_bottom() + Vec2::new(12.0, -65.0) * self.zoom
            } else {
                r.left_bottom() + Vec2::new(0.0, 2.0)
            },
            Align2::LEFT_TOP,
            status,
            FontId::proportional(10.0 * self.zoom),
            MUTED,
        );
    }
    fn draw_pattern(&mut self, id: Id, previous: Pos2, pos: Pos2) {
        let Some(r) = self.pattern_rect(id) else {
            return;
        };
        let step_r = self.step_values(r);
        let fill = match &self.gesture {
            Some(Gesture::Pattern { fill, .. }) => *fill,
            _ => None,
        };
        let Some(text) = self.project.element_mut(id).and_then(Element::text_mut) else {
            return;
        };
        let Some(m) = parser::parse(text) else {
            return;
        };
        let mut pattern = (*m.pattern).clone();
        let count = if m.kind == Kind::Steps {
            m.length.round().clamp(1.0, 32.0) as usize
        } else {
            pattern.count
        };
        if m.pattern.gate_grid {
            pattern.count = count;
            let fill = fill.unwrap_or(true);
            let samples = previous.distance(pos).ceil().max(1.0) as usize;
            for n in 0..=samples {
                let point = previous.lerp(pos, n as f32 / samples as f32);
                for i in 0..count {
                    if Self::gate_cell(r, count, i).contains(point) {
                        pattern.enabled[i] = fill;
                    }
                }
            }
            squigs::sequence::write_pattern(text, &pattern, "GATES");
            return;
        }
        let r = if m.kind == Kind::Steps { step_r } else { r };
        // Resample existing curves before drawing so untouched regions retain their shape.
        let count = if m.kind == Kind::Curve && count < 256 {
            let old = pattern.values;
            for i in 0..256 {
                let phase = i as f32 * count as f32 / 256.0;
                let a = phase.floor() as usize;
                pattern.values[i] = old[a] + (old[(a + 1) % count] - old[a]) * phase.fract();
            }
            256
        } else {
            count
        };
        pattern.count = count;
        let index = |x: f32| {
            (((x - r.left()) / r.width() * count as f32).floor().max(0.0) as usize).min(count - 1)
        };
        let (a, b) = (index(previous.x), index(pos.x));
        let (low, high) = pattern_range(pattern.mode);
        for i in a.min(b)..=a.max(b) {
            let x = r.left() + r.width() * (i as f32 + 0.5) / count as f32;
            let t = if (pos.x - previous.x).abs() < 1.0 {
                1.0
            } else {
                ((x - previous.x) / (pos.x - previous.x)).clamp(0.0, 1.0)
            };
            let y = previous.y + (pos.y - previous.y) * t;
            let value = low + ((r.bottom() - y) / r.height()).clamp(0.0, 1.0) * (high - low);
            pattern.values[i] = if pattern.mode == squigs::sequence::ValueMode::Notes {
                value.round()
            } else {
                value
            };
        }
        squigs::sequence::write_pattern(
            text,
            &pattern,
            if m.kind == Kind::Curve {
                "POINTS"
            } else {
                "VALUES"
            },
        );
    }
    fn begin_inline(&mut self, id: Id, target: InlineTarget) {
        self.finish_inline();
        self.close_inspector();
        let Some(m) = self.project.element(id).and_then(|e| {
            if let Drawing::Rectangle { text, .. } = &e.drawing {
                parser::parse(text)
            } else {
                None
            }
        }) else {
            return;
        };
        let text = match target {
            InlineTarget::Parameter(p) => format!(
                "{}",
                if p == Param::Frequency && m.kind == Kind::Clock {
                    m.frequency * 60.0
                } else {
                    p.value(&m)
                }
            ),
            InlineTarget::Step(i) => {
                if m.pattern.mode == squigs::sequence::ValueMode::Notes {
                    squigs::sequence::note_name(m.pattern.values[i])
                } else {
                    m.pattern.values[i].to_string()
                }
            }
        };
        self.inline_edit = Some(InlineEdit {
            id,
            target,
            text,
            before: self.project.clone(),
            focus: true,
        });
    }
    fn inline_ui(&mut self, ctx: &egui::Context) {
        let Some(edit) = &self.inline_edit else {
            return;
        };
        let r = match edit.target {
            InlineTarget::Parameter(p) => self.chip_rect(edit.id, p),
            InlineTarget::Step(_) => self.pattern_rect(edit.id),
        };
        let Some(r) = r else {
            self.inline_edit = None;
            return;
        };
        let mut finish = false;
        let edit = self.inline_edit.as_mut().unwrap();
        egui::Area::new("inline-value".into())
            .order(egui::Order::Foreground)
            .fixed_pos(r.left_top())
            .show(ctx, |ui| {
                let response = ui.add(
                    egui::TextEdit::singleline(&mut edit.text)
                        .desired_width(r.width().max(100.0))
                        .font(FontId::proportional(16.0))
                        .margin(Vec2::splat(3.0)),
                );
                if edit.focus {
                    response.request_focus();
                    if let Some(mut state) = egui::TextEdit::load_state(ctx, response.id) {
                        state
                            .cursor
                            .set_char_range(Some(egui::text::CCursorRange::two(
                                egui::text::CCursor::new(0),
                                egui::text::CCursor::new(edit.text.chars().count()),
                            )));
                        state.store(ctx, response.id);
                    }
                    edit.focus = false;
                } else {
                    finish = response.lost_focus() || ctx.input(|i| i.key_pressed(Key::Enter));
                }
            });
        if finish {
            self.finish_inline();
        }
    }
    fn finish_inline(&mut self) {
        let Some(edit) = self.inline_edit.take() else {
            return;
        };
        let Some(text) = self
            .project
            .element_mut(edit.id)
            .and_then(Element::text_mut)
        else {
            return;
        };
        let Some(m) = parser::parse(text) else {
            return;
        };
        let numeric = parse_canvas_number(&edit.text);
        match edit.target {
            InlineTarget::Parameter(p) => {
                if let Some(value) = numeric {
                    let value = if p == Param::Frequency
                        && m.kind == Kind::Clock
                        && !edit.text.trim().to_ascii_lowercase().ends_with("hz")
                    {
                        value / 60.0
                    } else {
                        value
                    };
                    p.write(text, p.edit_value(m.kind, value));
                }
            }
            InlineTarget::Step(i) => {
                let value = if m.pattern.mode == squigs::sequence::ValueMode::Notes {
                    squigs::sequence::note_number(&edit.text).or(numeric)
                } else {
                    numeric
                };
                if let Some(value) = value {
                    let mut pattern = (*m.pattern).clone();
                    pattern.values[i] = value;
                    squigs::sequence::write_pattern(
                        text,
                        &pattern,
                        if m.kind == Kind::Curve {
                            "POINTS"
                        } else {
                            "VALUES"
                        },
                    );
                }
            }
        }
        self.history.record(edit.before, &self.project);
    }

    fn inspector_ui(&mut self, ctx: &egui::Context) {
        let Some(id) = self.inspector else {
            return;
        };
        let Some(element) = self.project.element(id) else {
            self.close_inspector();
            return;
        };
        if self.canvas_label {
            let Some(r) = self.bounds(element) else {
                return;
            };
            let text = match &element.drawing {
                Drawing::Rectangle { text, .. } | Drawing::Text { text, .. } => text,
                _ => return,
            };
            let rectangle = matches!(element.drawing, Drawing::Rectangle { .. });
            let module = element.module();
            let graphical = module.as_ref().is_some_and(|m| {
                matches!(
                    m.kind,
                    Kind::Steps
                        | Kind::Curve
                        | Kind::Modal
                        | Kind::Scope
                        | Kind::Adsr
                        | Kind::Mix
                        | Kind::Keyboard
                        | Kind::PianoRoll
                        | Kind::Pan
                        | Kind::Tts
                ) || m.data.is_some()
            });
            let mut label_rect = if rectangle {
                r.shrink(10.0 * self.zoom)
            } else {
                r
            };
            if rectangle && module.as_ref().is_some_and(|m| m.outputs().len() > 1) {
                label_rect.max.x -= 48.0 * self.zoom;
            }
            let mut font_size = if !rectangle {
                element.font_size
            } else if graphical {
                20.0
            } else if element.compact && module.is_some() {
                24.0
            } else if text.lines().count() > 1 {
                30.0
            } else {
                36.0
            } * self.zoom;
            let ink = color(element.color);
            let width = if rectangle {
                label_rect.width().max(1.0)
            } else {
                (self.canvas.right() - r.left()).max(80.0)
            };
            let measure = |font_size| {
                ctx.fonts(|fonts| fonts.layout(text.clone(), sketch_font(font_size), ink, width))
            };
            let mut galley = measure(font_size);
            if rectangle {
                for _ in 0..12 {
                    if galley.size().y <= label_rect.height() && galley.size().x <= width {
                        break;
                    }
                    font_size *= (label_rect.height() / galley.size().y)
                        .min(width / galley.size().x)
                        .clamp(0.5, 0.9);
                    galley = measure(font_size);
                }
            }
            let origin = if !rectangle {
                r.min
            } else if graphical {
                r.min + Vec2::splat(12.0 * self.zoom)
            } else {
                Pos2::new(
                    label_rect.left(),
                    label_rect.center().y - galley.size().y / 2.0,
                )
            };
            let finish = ctx.input(|i| i.events.iter().any(|event| matches!(event,
                egui::Event::Key { key: Key::Enter, pressed: true, repeat: false, modifiers, .. } if !modifiers.shift && !modifiers.alt)));
            let mut lost = false;
            egui::Area::new("canvas-module-text".into())
                .order(egui::Order::Foreground)
                .fixed_pos(origin)
                .constrain(false)
                .show(ctx, |ui| {
                    if let Some(text) = self.project.element_mut(id).and_then(Element::text_mut) {
                        let response = ui.add(
                            egui::TextEdit::multiline(text)
                                .return_key(egui::KeyboardShortcut::new(
                                    egui::Modifiers::SHIFT,
                                    Key::Enter,
                                ))
                                .desired_width(width)
                                .desired_rows(1)
                                .frame(false)
                                .margin(egui::Margin::ZERO)
                                .text_color(ink)
                                .horizontal_align(if rectangle && !graphical {
                                    egui::Align::Center
                                } else {
                                    egui::Align::LEFT
                                })
                                .font(sketch_font(font_size)),
                        );
                        if self.focus_text {
                            response.request_focus();
                            self.focus_text = false;
                        } else {
                            lost = response.lost_focus();
                        }
                        if finish {
                            response.surrender_focus();
                        }
                    }
                });
            if finish || lost {
                self.close_inspector();
            }
            return;
        }
        let target = if let Drawing::Arrow { to, .. } = &element.drawing {
            to.attached
                .and_then(|id| self.project.element(id))
                .filter(|e| !matches!(e.drawing, Drawing::Text { .. }))
                .and_then(|e| e.module())
                .map(|m| m.kind)
        } else {
            None
        };
        let source_kind = if let Drawing::Arrow { from, .. } = &element.drawing {
            from.attached
                .and_then(|id| self.graph.nodes.iter().find(|n| n.id == id))
                .map(|n| (n.module.kind, n.module.outputs().to_vec()))
        } else {
            None
        };
        let monitor = self.audio.as_ref().and_then(|a| {
            a.monitor(if let Drawing::Arrow { from, .. } = &element.drawing {
                from.attached.unwrap_or(id)
            } else {
                id
            })
        });
        let mut open = true;
        let mut done = false;
        let finish = ctx.input(|i| {
            i.events.iter().any(|event| {
                matches!(event,
            egui::Event::Key { key: Key::Enter, pressed: true, repeat: false, modifiers, .. }
                if !modifiers.shift && !modifiers.alt)
            })
        });
        egui::Window::new("A little detail").id("inspector".into()).open(&mut open)
            .default_width(330.0).resizable(false).collapsible(false).vscroll(true).max_height(ctx.screen_rect().height()-210.0)
            .default_pos(Pos2::new(ctx.screen_rect().right() - 330.0, 155.0))
            .show(ctx, |ui| {
                let Some(e) = self.project.element_mut(id) else { return; };
                let framed = e.group.is_some();
                let rectangle = matches!(e.drawing, Drawing::Rectangle { .. });
                let line = e.is_line();
                let line_role = e.role();
                let line_module = if line { e.module() } else { None };
                if let Some(asset)=&e.asset {
                    ui.label(&asset.name);
                    ui.label(format!("{} bytes · embedded source",asset.bytes.len()));
                    ui.label(egui::RichText::new(&asset.source).small().color(MUTED));
                    if let Some(data)=&asset.prepared {
                        ui.label(data.data_type().label());
                        if let Some(notice)=&data.notice {ui.label(notice);}
                    }
                }
                if e.asset.is_some() || e.module().is_some_and(|m|matches!(m.kind, Kind::TextFile | Kind::Picture | Kind::TextFx)) {
                    if ui.button(if e.expanded_size.is_some(){"Expand preview"}else{"Collapse preview"}).clicked() {
                        if let Drawing::Rectangle{size,..}=&mut e.drawing {
                            if let Some(expanded)=e.expanded_size.take(){*size=expanded;}else{e.expanded_size=Some(*size);*size=[size[0].min(180.0),100.0];}
                        }
                    }
                    if e.module().is_some_and(|m| matches!(m.kind,Kind::Sampler|Kind::Granular)) {
                        ui.label("Drop another audio file on this module to replace its sample and keep all connections. Sampler Position sets the region start; Granular Position sets the grain center. Trigger restarts; unpatched Trigger plays automatically.");
                    } else if e.module().is_some_and(|m| m.kind == Kind::Wavetable) {
                        ui.label("Drop another audio file on this module to replace its waves and keep all connections. Cable freehand lines into it to add their shapes.");
                    } else { ui.label("Position: 0…1, replaces the internal scan when connected. Negative Speed reverses. Source files are never modified."); }
                }
                if e.module().is_some_and(|m| squigs::live_media::is_live(m.kind)) {
                    ui.label("Whole picture/text cables feed this module. Feedback reuses its previous result; Frame rate sets the update pace. Freeze holds both the result and scan; Restart restores the source. Images use up to 64×64 pixels; text uses 256 characters. Scan outputs read this live preview. Drop an image/text file to replace the source.");
                }
                if let Some(module)=e.module().filter(|m|matches!(m.kind,Kind::Tts|Kind::TextFile|Kind::TextFx)) {
                    if e.asset.is_none() && rectangle {
                        let mut words=e.text_input.clone().unwrap_or_else(||if module.kind==Kind::Tts {module.speech.to_string()}else{module.data.as_ref().and_then(|d|d.text()).unwrap_or("").to_owned()});
                        ui.label(if module.kind==Kind::Tts{"Words to speak (used when no text source is connected)"}else{"Text contents"});
                        if ui.add(egui::TextEdit::multiline(&mut words).return_key(egui::KeyboardShortcut::new(egui::Modifiers::SHIFT,Key::Enter)).desired_rows(5).desired_width(276.0).char_limit(2000)).changed(){e.text_input=Some(words);}
                    }
                }
                if self.parameter_focus.is_none() {
                    if rectangle { ui.checkbox(&mut e.compact, "Compact module label"); }
                    if matches!(e.drawing, Drawing::Text { .. }) { ui.add(egui::Slider::new(&mut e.font_size, 12.0..=72.0).text("Text size")); }
                }
                if matches!(e.drawing, Drawing::Freehand { .. }) {
                    if let Some(drawn) = e.line.as_mut().filter(|_| line_module.is_some()) {
                        let automatic = "Automatic, from its cables";
                        egui::ComboBox::from_id_salt("line-role")
                            .selected_text(drawn.chosen.map(|r| r.label()).unwrap_or(automatic))
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut drawn.chosen, None, automatic);
                                for role in squigs::lines::Role::CHOICES {
                                    ui.selectable_value(&mut drawn.chosen, Some(role), role.label());
                                }
                            });
                    }
                }
                    if let Some(group) = e.group.as_mut() {
                        ui.horizontal(|ui| {
                            ui.label("Voices");
                            let mut voices = group.voices.max(1);
                            if ui.add(egui::DragValue::new(&mut voices).range(1..=squigs::poly::MOST as u8).speed(0.05)).changed() {
                                group.voices = if voices > 1 { voices } else { 0 };
                            }
                        });
                        ui.label("More than one: a KEYBOARD or PIANO ROLL outside the frame plays it as that many copies, one per note.");
                    }
                if line && line_module.is_none() {
                    ui.label("A drawn line. Draw a cable from it to a module and it starts to sound.");
                } else if let Some(text) = e.text_mut() {
                    if line {
                        ui.label(egui::RichText::new(format!("This line is a {}.", line_role.label())).color(color(MINT)));
                    } else if self.parameter_focus.is_none() {
                        ui.label(egui::RichText::new(if framed { "THE NAME OF THE FRAME" } else { "THE WORDS ARE THE MODULE" }).size(10.0).color(MUTED));
                        let response = ui.add(egui::TextEdit::multiline(text).return_key(egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, Key::Enter)).font(FontId::proportional(17.0)).desired_rows(4).desired_width(276.0).hint_text("OSC\n220 Hz\nSINE").char_limit(10000));
                        if self.focus_text { response.request_focus(); self.focus_text = false; }
                    }
                    if let Some(m) = if framed { None } else if rectangle { parser::parse(text) } else { line_module } {
                        ui.label(egui::RichText::new(m.kind.name()).color(color(MINT)));
                        if let Some(monitor)=&monitor {
                            ui.horizontal_wrapped(|ui|{for &port in m.outputs(){if ui.selectable_label(monitor.output.load(Ordering::Relaxed)==port as usize,m.kind.output_label(port)).clicked(){monitor.output.store(port as usize,Ordering::Relaxed);}}});
                        }
                        for &param in m.kind.parameters() {
                            if self.parameter_focus.is_some_and(|p| p != param) { continue; }
                            let bpm = m.kind == Kind::Clock && param == Param::Frequency;
                            let scale = if bpm { 60.0 } else { 1.0 };
                            let mut value = param.value(&m) * scale;
                            let base = param.value(&m);
                            let speed = ((scrub_for_kind(m.kind,param, base, 1.0, false) - base).abs()
                                .max((base - scrub_for_kind(m.kind,param, base, -1.0, false)).abs()) * scale).max(0.000001);
                            ui.horizontal(|ui| {
                                ui.label(if bpm { "Tempo" } else { param.label() });
                                if let Some(monitor)=&monitor { ui.label(egui::RichText::new(format!("→ {:.3}", monitor.parameter(param))).size(10.0).color(color(MINT))); }
                                if ui.add(egui::DragValue::new(&mut value).speed(speed).range((*param.edit_range(m.kind).start()*scale)..=(*param.edit_range(m.kind).end()*scale)).suffix(format!(" {}", if bpm {"BPM"} else {param.unit()}))).changed() && value.is_finite() {
                                    param.write(text, param.edit_value(m.kind,value / scale));
                                }
                            });
                            if param == Param::Gate { ui.label("Signal ≥ 0.5 opens the gate. HOLD captures on the rising edge."); }
                            if param == Param::Time { ui.label("Delay memory: one sample to 2 seconds."); }
                        }
                        if m.kind == Kind::Modal && self.parameter_focus.is_none() {
                            resonator::settings(ui, text, &m);
                        }
                        if matches!(m.kind, Kind::Steps | Kind::Curve | Kind::Quantizer) && self.parameter_focus.is_none() {
                            pattern_settings(ui, text, &m);
                        }
                        if matches!(m.kind, Kind::Steps | Kind::Curve) {
                            let mode = if self.graph.edges.iter().any(|edge| self.graph.nodes[edge.to].id==id && edge.parameter==Some(Param::Position)) { "Position driven" } else if self.graph.edges.iter().any(|edge| self.graph.nodes[edge.to].id==id && edge.parameter==Some(Param::ClockInput)) {"Externally clocked"} else {"Internal clock"};
                            ui.colored_label(color(MINT), mode);
                            ui.label("Edit bars / draw curves on the canvas. Alt-click a step for a rest; double-click to type a value.");
                        }
                        if matches!(m.kind, Kind::Osc | Kind::Lfo | Kind::Synth) && self.parameter_focus.is_none() {
                            ui.horizontal(|ui| {
                                for (wave, name) in [(Wave::Sine, "SINE"), (Wave::Saw, "SAW"), (Wave::Square, "SQUARE")] {
                                    if ui.selectable_label(m.wave == wave, name).clicked() { parser::set_parameter(text, &["SINE", "SIN", "SAW", "SAWTOOTH", "SQUARE", "PULSE"], name); }
                                }
                            });
                        }
                        if matches!(m.kind, Kind::Lpf | Kind::Hpf | Kind::Bpf | Kind::Notch) && self.parameter_focus.is_none() {
                            ui.horizontal(|ui| {
                                ui.label("Model");
                                for model in squigs::filters::Model::ALL {
                                    if ui.selectable_label(m.model == model, model.name()).clicked() { parser::set_parameter(text, &["MODEL"], &format!("MODEL {}", model.name())); }
                                }
                            }).response.on_hover_text("CLEAN: 12 dB, no colour. LADDER: 24 dB, rounds loud input. GRIT: 12 dB, its resonance distorts. LADDER and GRIT self-oscillate from Q 20.");
                        }
                        if m.kind == Kind::Tts {
                            ui.label("Text → body: local Fred speech, prepared in the background. Add SAY hello to speak directly. Frequency 120 = original pitch; Speed 1 = original pace. Patch Trigger for one-shot speech: waits for a rising edge, restarts on each pulse, then stops. Reset also restarts. Unpatched: Loop 0 plays once.");
                            ui.label("Numeric → Vowel index: 0 AH · 1 EH · 2 EE · 3 OH · 4 OO. Formant shift, Voicing and Breathiness apply to this vowel mode. These are primitive engines, not editable composite patches.");
                        }
                        if m.kind == Kind::Convert {ui.label("Select: 0 direct · 1 bipolar · 2 MIDI→Hz · 3 gate · 4 vowel index.");}
                        if m.kind == Kind::Mix {
                            ui.label("A = body input. Patch B, C and D into their blue input boxes. Each channel has its own signed level; Gain controls the whole mix.");
                        }
                        if m.kind == Kind::Lpg {
                            ui.label("Patch a gate or envelope into Gate (0–1). Opening controls brightness and loudness; Release sets the ringing tail.");
                        }
                        if m.kind == Kind::Adsr {
                            ui.checkbox(&mut self.gate_latch, "Keyboard gate latch");
                            ui.label("G / latch is used only when Gate has no cable.");
                        }
                        ui.label(egui::RichText::new("Blue boxes accept any signal, at audio rate. Multiple cables add to the base value.").size(11.0).color(MUTED));
                        if self.parameter_focus.is_some() && ui.button("All module settings").clicked() { self.parameter_focus = None; }
                    } else { ui.label("An ordinary drawing. Name a rectangle OSC, LPF, or another module to give it a voice."); }
                } else if let Drawing::Arrow { from, to } = &mut e.drawing {
                    ui.label("Connection interpretation");
                    egui::ComboBox::from_id_salt("conversion").selected_text(e.conversion.label()).show_ui(ui,|ui| {
                        for conversion in squigs::media::Conversion::ALL {ui.selectable_value(&mut e.conversion,conversion,conversion.label());}
                    });
                    if e.conversion == squigs::media::Conversion::Media { ui.label("The complete picture or text is read at the destination’s frame rate. Feedback on the destination blends its own previous result."); } else { ui.label("Conversion runs before amount and offset. Text → speech prepares the complete text off the audio thread."); }
                    if let Some((kind, ports))=&source_kind {
                        egui::ComboBox::from_id_salt("source_port").selected_text(kind.output_label(from.output)).show_ui(ui, |ui| {
                            for &port in ports { ui.selectable_value(&mut from.output, port, kind.output_label(port)); }
                        });
                        if let Some(monitor)=&monitor { monitor.output.store(from.output as usize,Ordering::Relaxed); }
                    }
                    if let Some(kind) = target {
                        ui.label(format!("Destination: {}", kind.name()));
                        let old_target = to.parameter;
                        egui::ComboBox::from_id_salt("target_port").selected_text(to.parameter.map(|p| p.label()).unwrap_or("Signal input")).show_ui(ui, |ui| {
                            if kind.has_input() { ui.selectable_value(&mut to.parameter, None, "Signal input (body)"); }
                            for &param in kind.parameters() { ui.selectable_value(&mut to.parameter, Some(param), param.label()); }
                        });
                        if old_target != to.parameter { e.amount = to.parameter.map(Param::default_amount).unwrap_or(1.0); e.offset = 0.0; e.mapping = Mapping::Linear; }
                        if to.parameter.is_some() {
                            ui.horizontal(|ui| {
                                ui.selectable_value(&mut e.mapping, Mapping::Linear, "Add to base");
                                if ui.selectable_value(&mut e.mapping, Mapping::Replace, "Replace base").changed() { e.amount=1.0; }
                            });
                        }
                        if matches!(to.parameter, Some(Param::Frequency | Param::Cutoff)) {
                            ui.horizontal(|ui| {
                                if ui.selectable_value(&mut e.mapping, Mapping::Linear, "Hz").changed() { e.amount = to.parameter.unwrap().default_amount(); }
                                if ui.selectable_value(&mut e.mapping, Mapping::Octaves, "Octaves").changed() { e.amount = 1.0; }
                            });
                        }
                        if e.conversion != squigs::media::Conversion::Media {
                        let unit = if e.mapping == Mapping::Octaves { "oct" } else { to.parameter.map(|p| p.unit()).unwrap_or("×") };
                        ui.horizontal(|ui| { ui.label("Amount"); ui.add(egui::DragValue::new(&mut e.amount).speed(0.01).suffix(format!(" {unit}"))); });
                        ui.horizontal(|ui| { ui.label("Offset"); ui.add(egui::DragValue::new(&mut e.offset).speed(0.01).suffix(format!(" {unit}"))); });
                        ui.label(match e.mapping {Mapping::Octaves => "(Base + summed Hz cables) × 2^(summed octave cables).", Mapping::Replace => "Base is omitted. All cable contributions still sum at this parameter.", Mapping::Linear => "Contribution = source × amount + offset. All contributions add to the base value."});
                        ui.separator();
                        ui.label("Feedback timing");
                        ui.horizontal(|ui| {
                            ui.selectable_value(&mut e.timing, Timing::Auto, "Auto");
                            ui.selectable_value(&mut e.timing, Timing::Delayed, "1 sample");
                            ui.selectable_value(&mut e.timing, Timing::Immediate, "Prefer live");
                        });
                        if self.graph.edges.iter().any(|edge| edge.id == id && edge.feedback) { ui.colored_label(color(PARAMETER), "z⁻¹: this cable reads the previous sample"); }
                        ui.label("Set another cable to 1 sample to move the cycle boundary. Feedback has no hidden limiter; use GAIN, CLIP or DRIVE in your patch.");
                        }
                    } else { ui.label("Connect both ends to recognized modules to carry a signal."); }
                    ui.checkbox(&mut e.stereo, "Keep left and right")
                        .on_hover_text("If what comes in is stereo. Off, the cable carries the middle, as cables of older sketches do.");
                    if self.graph.edges.iter().any(|edge| edge.id == id && edge.stereo) {
                        ui.colored_label(color(MINT), "Stereo");
                    }
                    ui.add(egui::Slider::new(&mut e.bend, -500.0..=500.0).text("Curve"));
                    if ui.button("Reset curve").clicked() { e.bend = 0.0; }
                }
                self.midi_control_ui(ui, id);
                if let Some(monitor)=&monitor { scope_widget(ui, monitor); }
                ui.separator();
                done = ui.button("Done").clicked();
                ui.label(egui::RichText::new("Enter to finish · Shift+Enter for a new line").size(10.0).color(MUTED));
            });
        if !open || done || finish {
            if let Some(focus) = ctx.memory(|m| m.focused()) {
                ctx.memory_mut(|m| m.surrender_focus(focus));
            }
            self.close_inspector();
        }
    }

    fn save(&mut self, ctx: &egui::Context, save_as: bool) -> bool {
        self.finish_inline();
        self.commit_edit();
        if self.inspector.is_some() {
            self.edit_before = Some(self.project.clone());
        }
        // A sketch opened from a legacy .exaclibre file is saved under a new .squigs name,
        // so the old file is left as it was.
        let legacy = self.path.as_deref().filter(|p| project::is_legacy(p));
        let path = if save_as || self.path.is_none() || legacy.is_some() {
            let mut dialog = rfd::FileDialog::new()
                .add_filter("Squigs sketch", &[project::EXTENSION])
                .set_file_name(format!("my-sketch.{}", project::EXTENSION));
            if let Some(old) = self.path.as_deref().or(self.recovered_from.as_deref()) {
                if let Some(dir) = old.parent() {
                    dialog = dialog.set_directory(dir);
                }
                if let Some(stem) = old.file_stem().and_then(|s| s.to_str()) {
                    let suffix = if self.path.is_none() {
                        " (recovered)"
                    } else {
                        ""
                    };
                    dialog = dialog.set_file_name(format!("{stem}{suffix}.{}", project::EXTENSION));
                }
            }
            dialog.save_file()
        } else {
            self.path.clone()
        };
        let Some(path) = path else {
            return false;
        };
        match project::save(&path, &self.project) {
            Ok(()) => {
                self.saved = self.project.clone();
                self.lesson = None;
                self.remember_sketch(&path);
                self.path = Some(path);
                self.recovered_from = None;
                self.notify(ctx, "Sketch saved.");
                true
            }
            Err(e) => {
                self.notify(ctx, format!("Could not save: {e}"));
                false
            }
        }
    }
    fn request(&mut self, action: PendingAction) {
        self.close_inspector();
        self.confirm = Some(action);
    }
    fn perform(&mut self, ctx: &egui::Context, action: PendingAction) {
        match action {
            PendingAction::Close => {
                self.saved = self.project.clone();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            PendingAction::New
            | PendingAction::Lesson
            | PendingAction::Example
            | PendingAction::Planning
            | PendingAction::Sequencing
            | PendingAction::Media
            | PendingAction::Instruments
            | PendingAction::Samples
            | PendingAction::Resonators
            | PendingAction::LiveMedia
            | PendingAction::Board(_) => {
                let before = self.project.clone();
                self.project = if matches!(action, PendingAction::New) {
                    Project::empty()
                } else if matches!(action, PendingAction::Lesson) {
                    squigs::lesson::sketch()
                } else if let PendingAction::Board(index) = action {
                    squigs::boards::BOARDS[index].1()
                } else if matches!(action, PendingAction::LiveMedia) {
                    squigs::live_media::demo_project()
                } else if matches!(action, PendingAction::Resonators) {
                    squigs::resonator::demo_project()
                } else if matches!(action, PendingAction::Samples) {
                    squigs::sampler::demo_project()
                } else if matches!(action, PendingAction::Instruments) {
                    Project::instrument_board()
                } else if matches!(action, PendingAction::Media) {
                    Project::media_board()
                } else if matches!(action, PendingAction::Sequencing) {
                    Project::sequencing_board()
                } else if matches!(action, PendingAction::Planning) {
                    Project::planning_board()
                } else {
                    Project::default()
                };
                self.history.record(before, &self.project);
                self.lesson = matches!(action, PendingAction::Lesson).then_some(0);
                self.path = None;
                self.recovered_from = None;
                self.selection.clear();
                self.fitted = false;
            }
            PendingAction::Open => {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Squigs sketch", &project::OPEN_EXTENSIONS)
                    .pick_file()
                {
                    self.open_sketch(ctx, path);
                }
            }
            PendingAction::OpenDropped => {
                if let Some(path) = self.dropped_sketch.take() {
                    self.open_sketch(ctx, path);
                    let skipped = std::mem::take(&mut self.skipped_sketches);
                    if skipped > 0 {
                        let others = if skipped == 1 {
                            "1 other file was skipped.".to_owned()
                        } else {
                            format!("{skipped} other files were skipped.")
                        };
                        self.notify(ctx, format!("{} {others}", self.message));
                    }
                }
            }
        }
    }
    /// Opens the first one, after the unsaved-changes prompt.
    fn open_sketches(&mut self, sketches: Vec<PathBuf>) {
        let mut sketches = sketches.into_iter();
        if let Some(path) = sketches.next() {
            self.dropped_sketch = Some(path);
            self.skipped_sketches = sketches.len();
            self.request(PendingAction::OpenDropped);
        }
    }
    fn open_sketch(&mut self, ctx: &egui::Context, path: PathBuf) {
        match project::load(&path) {
            Ok(p) => {
                let before = std::mem::replace(&mut self.project, p);
                self.history.record(before, &self.project);
                self.saved = self.project.clone();
                self.remember_sketch(&path);
                self.path = Some(path);
                self.recovered_from = None;
                self.selection.clear();
                self.fitted = false;
                self.notify(ctx, "Sketch opened.");
            }
            Err(e) => self.notify(ctx, format!("Could not open: {e}")),
        }
    }
    fn confirmation(&mut self, ctx: &egui::Context) {
        let Some(action) = self.confirm else {
            return;
        };
        if !self.dirty() {
            self.confirm = None;
            self.perform(ctx, action);
            return;
        }
        egui::Modal::new("unsaved".into()).show(ctx, |ui| {
            ui.heading("Keep this sketch?");
            ui.label("There are unsaved changes.");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Save & continue").clicked() && self.save(ctx, false) {
                    self.confirm = None;
                    self.perform(ctx, action);
                }
                if ui.button("Discard changes").clicked() {
                    if matches!(action, PendingAction::Close) {
                        self.project = self.saved.clone();
                    }
                    self.confirm = None;
                    self.perform(ctx, action);
                }
                if ui.button("Cancel").clicked() {
                    self.confirm = None;
                }
            });
        });
    }
    fn retry_audio(&mut self) {
        self.finish_recording(&self.context.clone());
        self.open_audio(self.settings.output_device.clone());
        self.playing = false;
    }
    fn open_audio(&mut self, device: Option<String>) {
        self.audio = None;
        match Audio::open_on(device.as_deref()) {
            Ok(a) => {
                a.set_volume(self.settings.gain());
                a.update(&self.graph);
                self.audio = Some(a);
                self.audio_error = None;
            }
            Err(e) => self.audio_error = Some(e),
        }
    }
    /// A chosen device that was unplugged falls back to the default one, stopped, so
    /// a sketch doesn't suddenly play on other speakers. The choice is kept for when
    /// the device comes back.
    fn audio_lost(&mut self, ctx: &egui::Context, lost: &str, fallback: bool) {
        self.playing = false;
        if !fallback {
            self.audio_error = Some("Audio device disconnected. Reconnect it and retry.".into());
            return;
        }
        self.finish_recording(ctx);
        // Not the chosen device again: one that keeps failing must not reopen forever.
        self.open_audio(None);
        if let Some(a) = &self.audio {
            let text = format!("{lost} disconnected · now on {}", a.device_name);
            self.notify(ctx, text);
        }
    }

    fn place_module(&mut self, entry: &catalog::Entry) {
        self.close_inspector();
        let before = self.project.clone();
        let center = self.world(self.canvas.center());
        let size = module_size(entry.kind);
        let mut position = [center[0] - size[0] / 2.0, center[1] - size[1] / 2.0];
        for _ in 0..12 {
            let overlaps = self.project.elements.iter().any(|e| match e.drawing {
                Drawing::Rectangle {
                    position: p,
                    size: s,
                    ..
                } => {
                    position[0] < p[0] + s[0] + 15.0
                        && position[0] + size[0] + 15.0 > p[0]
                        && position[1] < p[1] + s[1] + 15.0
                        && position[1] + size[1] + 15.0 > p[1]
                }
                _ => false,
            });
            if !overlaps {
                break;
            }
            position[0] += 24.0;
            position[1] += 24.0;
        }
        let id = self.project.add(
            Drawing::Rectangle {
                position,
                size,
                text: entry.example.into(),
            },
            self.color,
        );
        if let Some(e) = self.project.element_mut(id) {
            e.compact = true;
            if squigs::live_media::is_live(entry.kind) {
                e.exposed = Some(vec![Param::Feedback, Param::Freeze, Param::FrameRate]);
            } else if matches!(entry.kind, Kind::Tts | Kind::TextFile | Kind::Convert) {
                e.exposed = Some(vec![]);
            }
        }
        self.history.record(before, &self.project);
        self.tool = Tool::Select;
        self.selection.clear();
        self.selection.insert(id);
        // Placement is one undo step; labels remain ordinary editable text.
        self.sync_graph();
    }

    fn modules_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let mut insert = None;
        let mut pin = None;
        search_field(
            ui,
            &mut self.module_query,
            &format!("Search {} modules", catalog::MODULES.len()),
        );
        ui.add_space(4.0);
        let searching = !self.module_query.trim().is_empty();
        let pinned_codes = self.settings.pinned.clone();
        let mut open = self.current_group;
        // One module row; right-click pins or unpins it.
        let mut module_row = |ui: &mut egui::Ui, entry: &'static catalog::Entry, salt: &str| {
            let name = plain_name(entry.code);
            let response = Row {
                glyph: Some(entry.category),
                action: Some(Icon::Plus),
                ..Row::new(&name)
            }
            .show(ui, (salt, entry.code));
            let help = format!(
                "{}\n\n{}\n\nAliases: {}\n\nClick to place · right-click to pin",
                entry.description, entry.parameters, entry.aliases
            );
            help_beside(ui, &response, &help);
            if response.clicked() {
                insert = Some(entry);
            }
            let pinned = pinned_codes.iter().any(|c| c == entry.code);
            response.context_menu(|ui| {
                if ui
                    .button(if pinned { "Unpin" } else { "Pin to the top" })
                    .clicked()
                {
                    pin = Some((entry.code, !pinned));
                    ui.close_menu();
                }
            });
        };
        egui::ScrollArea::vertical()
            .id_salt("module-list")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut count = self.own_modules_ui(ui);
                if !searching {
                    section(ui, "Pinned", "pinned-title", None);
                    let pinned: Vec<&'static catalog::Entry> = pinned_codes
                        .iter()
                        .filter_map(|code| catalog::MODULES.iter().find(|e| e.code == code))
                        .collect();
                    if pinned.is_empty() {
                        inset(ui, |ui| {
                            ui.label(
                                egui::RichText::new("Right-click a module to pin it here.")
                                    .size(11.5)
                                    .color(MUTED),
                            );
                        });
                    }
                    for entry in pinned {
                        module_row(ui, entry, "pinned");
                    }
                }
                for &category in catalog::CATEGORIES {
                    let entries: Vec<&'static catalog::Entry> = catalog::MODULES
                        .iter()
                        .filter(|e| e.category == category && e.matches(&self.module_query))
                        .collect();
                    count += entries.len();
                    let shown = if searching {
                        !entries.is_empty()
                    } else {
                        open == Some(category)
                    };
                    if !shown {
                        continue;
                    }
                    let title = side::short_category(category);
                    let fold = if searching { None } else { Some(true) };
                    if section(ui, title, ("menu-group", category), fold).clicked() {
                        open = None;
                    }
                    for entry in entries {
                        module_row(ui, entry, "module");
                    }
                }
                if !searching {
                    section(ui, "Categories", "categories-title", None);
                    for &category in catalog::CATEGORIES {
                        let total = catalog::MODULES
                            .iter()
                            .filter(|e| e.category == category)
                            .count();
                        let label = total.to_string();
                        let here = open == Some(category);
                        let response = Row {
                            glyph: Some(category),
                            shortcut: &label,
                            selected: here,
                            ..Row::new(side::short_category(category))
                        }
                        .show(ui, ("category", category));
                        if response.clicked() {
                            open = if here { None } else { Some(category) };
                        }
                    }
                }
                if count == 0 {
                    ui.add_space(8.0);
                    heading(
                        ui,
                        "No matching modules. Try ‘filter’, ‘noise’, or ‘glide’.",
                    );
                }
                ui.add_space(12.0);
            });
        self.current_group = open;
        if let Some((code, add)) = pin {
            self.change_settings(|s| {
                s.pinned.retain(|c| c != code);
                if add {
                    s.pinned.push(code.to_owned());
                }
            });
        }
        if let Some(entry) = insert {
            self.place_module(entry);
            self.notify(
                ctx,
                format!("{} placed. Draw an arrow to connect it.", entry.code),
            );
        }
    }

    fn help_ui(&mut self, ctx: &egui::Context) {
        let mut open = self.help;
        let mut insert = None;
        egui::Window::new("Cheatsheet").open(&mut open).default_width(620.0).resizable(true).collapsible(false)
            .default_pos([320.0, 155.0]).show(ctx, |ui| {
                ui.label(egui::RichText::new("A box. A name. A sound.").font(sketch_font(34.0)).color(color(MINT)));
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.reference_tab, 0, "Start here & recipes");
                    ui.selectable_value(&mut self.reference_tab, 1, format!("All {} modules", catalog::MODULES.len()));
                    ui.selectable_value(&mut self.reference_tab, 2, "Keyboard & routing");
                });
                ui.separator();
                egui::ScrollArea::vertical().id_salt(("reference", self.reference_tab)).max_height((ctx.screen_rect().height() - 310.0).max(180.0)).show(ui, |ui| {
                    match self.reference_tab {
                        0 => {
                            ui.label("Drag blue values to change them directly. Shift-drag is fine adjustment; double-click a value to type. Paint STEPS bars or draw a CURVE inside its box. Alt-click a step to rest.\n\n1. Draw a rectangle (R). Type a module name on its first line.\n2. Draw another box named OUT.\n3. Connect the boxes with the arrow tool (A).\n4. Click Play or press Space. Double-click any box to change its sound.");
                            ui.add_space(8.0);
                            ui.label(format!("Open Modules in the sidebar and click any of the {} modules.", catalog::MODULES.len()));
                            ui.label(egui::RichText::new("Small patches to try").font(sketch_font(28.0)).color(ACCENT));
                            for (title, recipe) in catalog::RECIPES {
                                ui.add_space(8.0); ui.label(egui::RichText::new(*title).strong());
                                ui.label(egui::RichText::new(*recipe).font(sketch_font(24.0)));
                                ui.separator();
                            }
                        }
                        1 => {
                            ui.add(egui::TextEdit::singleline(&mut self.module_query).hint_text("Filter the reference…").desired_width(f32::INFINITY));
                            let mut count = 0;
                            for &category in catalog::CATEGORIES {
                                let entries: Vec<_> = catalog::MODULES.iter().filter(|e| e.category == category && e.matches(&self.module_query)).collect();
                                if entries.is_empty() { continue; }
                                ui.add_space(10.0); ui.label(egui::RichText::new(category).size(17.0).color(ACCENT));
                                for entry in entries {
                                    count += 1;
                                    egui::CollapsingHeader::new(format!("{}  ·  {}", entry.code, entry.kind.name())).id_salt(("reference", entry.code)).show(ui, |ui| {
                                        ui.label(entry.description); ui.label(egui::RichText::new(entry.parameters).color(MUTED));
                                        ui.label(format!("Aliases: {}", entry.aliases));
                                        ui.label(egui::RichText::new(entry.example).font(sketch_font(25.0)));
                                        ui.horizontal(|ui| {
                                            if ui.button("+ Place module").clicked() { insert = Some(entry); }
                                            if ui.button("Copy label").clicked() { ctx.copy_text(entry.example.into()); }
                                        });
                                    });
                                }
                            }
                            if count == 0 { ui.label("No matches. Clear the filter to see all modules."); }
                        }
                        _ => {
                            ui.label(egui::RichText::new("Keyboard").size(17.0).color(ACCENT));
                            egui::Grid::new("shortcuts").striped(true).spacing([25.0, 8.0]).show(ui, |ui| {
                                for (action, key) in [("Select / pan", "V / H (1 / 2)"), ("Rectangle / arrow / text", "R / A / T (3 / 4 / 5)"), ("Pencil / line", "P / L (6 / 7)"), ("Frame / frame the selection", "F (8) / Cmd/Ctrl G"), ("Collapse or open a frame", "C"), ("Play / stop", "Space (Shift+Space: text space)"), ("Pan", "H, middle drag, scroll"), ("Zoom / fit", "Cmd/Ctrl-scroll, pinch / Shift+1"), ("Select several", "Shift-click or drag empty canvas"), ("Copy / paste / cut", "Cmd/Ctrl C / V / X"), ("Duplicate", "Cmd/Ctrl D"), ("Undo / redo", "Cmd/Ctrl Z / Shift+Cmd/Ctrl Z"), ("Save / open", "Cmd/Ctrl S / O"), ("Save as / new", "Shift+Cmd/Ctrl S / Cmd/Ctrl N"), ("Edit / finish", "Double-click / Enter (Shift+Enter: new line)"), ("Delete / cancel", "Delete / Escape"), ("Envelope gate", "Hold G or latch in ADSR panel"), ("Cheatsheet", "F1")] { ui.label(action); ui.label(key); ui.end_row(); }
                            });
                            ui.add_space(15.0);
                            ui.label(egui::RichText::new("Where an arrow goes").size(17.0).color(ACCENT));
                            ui.label("Named outputs: drag from Value, Gate, Trigger, Phase, or End. Each output is independent. STEPS waits for the first external Clock edge; Position overrides Clock. Reset wins over a simultaneous clock. Stop resets the patch; Play always starts from the beginning.");
                            ui.label("Every output is a universal signal. White solid cables enter body inputs; green dashed cables enter named blue parameter boxes. Source type never changes routing.");
                            ui.label("Drag from the white output dot, or press A and drag from a module. Select a cable and drag an end to repatch it. Drop on a blue box for modulation. Drag a blue box to scrub its base value; double-click to type. Double-click a cable to edit its amount, offset, units and timing.");
                            ui.label("Multiple signal inputs sum. Parameter value = base + sum(source × amount + offset). Frequency and cutoff also offer explicit octave mapping. External modulation runs at audio rate without base-value smoothing.");
                            ui.label("Connect CLOCK, audio, or any other signal to ADSR Gate. Values ≥ 0.5 open it. HOLD Gate captures on rising edges; without a Gate cable HOLD uses its own rate. Any signal may go to OUT, including LFOs and envelopes.");
                            ui.label("Self-loops and nested feedback are supported. z⁻¹ marks a one-sample causal boundary. Choose 1 sample on a different cable to move it. Feedback has no implicit attenuation or saturation. GAIN, DRIVE and CLIP are explicit processing choices; speaker protection happens only after OUT.");
                            ui.label(egui::RichText::new("Delay memory up to 2 seconds · no zero-delay algebraic loop solver · distortion 4× oversampled").size(11.0).color(MUTED));
                        }
                    }
                });
            });
        self.help = open;
        if let Some(entry) = insert {
            self.place_module(entry);
            self.notify(ctx, format!("{} placed.", entry.code));
        }
    }
}

impl eframe::App for Editor {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.store_session();
        self.finish_autosave();
    }
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && self.dirty() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.request(PendingAction::Close);
        }
        self.poll_media(ctx);
        self.poll_signals(ctx);
        self.poll_midi(ctx);
        self.library.poll(ctx);
        if self.sidebar != Some(SidebarTab::Library) {
            self.library.stop_audio();
        }
        self.keyboard(ctx);
        self.titlebar(ctx);
        self.sidebar_ui(ctx);
        self.canvas_ui(ctx);
        self.notices(ctx);
        self.inline_ui(ctx);
        self.inspector_ui(ctx);
        if self.help {
            self.help_ui(ctx);
        }
        if self.about {
            self.about_ui(ctx);
        }
        if let Some(error) = self.audio_error.clone() {
            egui::Area::new("audio-error".into())
                .anchor(Align2::LEFT_BOTTOM, [22.0, -60.0])
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(&error).color(Color32::from_rgb(226, 177, 134)),
                        );
                        if ui.button("Retry audio").clicked() {
                            self.retry_audio();
                        }
                    });
                });
        }
        self.confirmation(ctx);
        self.recovery_ui(ctx);
        self.sync_graph();
        self.lesson_ui(ctx);
        self.poll_autosave(ctx);
        self.perform_keyboard(ctx);
        if self.recording.as_ref().is_some_and(Recording::finished)
            || (self.recording.is_some()
                && self
                    .audio
                    .as_ref()
                    .is_some_and(|a| a.shared.failed.load(Ordering::Relaxed)))
        {
            self.finish_recording(ctx);
        }
        if let Some(a) = &self.audio {
            a.gate(
                self.gate_latch
                    || (ctx.input(|i| i.key_down(Key::G) && i.focused)
                        && !ctx.wants_keyboard_input()
                        && self.selected_keyboard().is_none()),
            );
            if a.shared.failed.load(Ordering::Relaxed) {
                let (lost, chosen) = (a.device_name.clone(), a.chosen);
                self.audio_lost(ctx, &lost, chosen);
            }
        }
        if self.playing {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
    }
}

fn color(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}
fn floating_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, Color32::from_rgb(48, 51, 62)))
        .corner_radius(14)
        .inner_margin(6)
        .shadow(egui::epaint::Shadow {
            offset: [0, 4],
            blur: 16,
            spread: 0,
            color: Color32::from_black_alpha(35),
        })
}

/// Screen-pixel sensitivity is independent of canvas zoom. Integrating each
/// delta keeps Shift transitions continuous and retains fractional integer edits.
// The same monotonic coordinate mapping drives scrubbing and chip fill.
// A signed asinh scale keeps both small signal values and large constants usable.
fn parameter_scale(kind: Kind, param: Param) -> Option<f32> {
    match param {
        Param::Frequency => Some(
            if matches!(
                kind,
                Kind::Osc
                    | Kind::Ring
                    | Kind::Reduce
                    | Kind::Tts
                    | Kind::Synth
                    | Kind::Kick
                    | Kind::Snare
                    | Kind::Hat
                    | Kind::Gendy
                    | Kind::Wavetable
                    | Kind::Struck
                    | Kind::Plucked
                    | Kind::Bowed
                    | Kind::Blown
                    | Kind::ColorNoise
                    | Kind::Crackle
            ) {
                10.0
            } else {
                0.1
            },
        ),
        Param::Cutoff => Some(10.0),
        Param::Time | Param::Attack | Param::Decay | Param::Release | Param::GrainSize => {
            Some(0.01)
        }
        Param::Density if kind == Kind::Dust => Some(10.0),
        Param::Density => Some(1.0),
        Param::Threshold if kind != Kind::Compare => Some(0.001),
        Param::Resonance => Some(0.1),
        Param::Drive
        | Param::Amplitude
        | Param::LevelA
        | Param::LevelB
        | Param::LevelC
        | Param::LevelD
        | Param::Value
        | Param::Operand
        | Param::InputC
        | Param::InputD
        | Param::LeftInput
        | Param::RightInput
        | Param::Threshold
        | Param::Speed => Some(1.0),
        Param::Formant => Some(0.25),
        _ => None,
    }
}
fn parameter_coordinate(kind: Kind, param: Param, value: f32) -> f32 {
    if matches!(
        param,
        Param::Time | Param::Attack | Param::Decay | Param::Release | Param::GrainSize
    ) {
        return (value / 0.01).ln_1p();
    }
    match parameter_scale(kind, param) {
        Some(scale) => (value / scale).asinh(),
        None => value,
    }
}
fn scrub_for_kind(kind: Kind, param: Param, value: f32, pixels: f32, fine: bool) -> f32 {
    let range = param.edit_range(kind);
    let min = *range.start();
    let max = *range.end();
    let value = if value.is_finite() {
        value.clamp(min, max)
    } else {
        param.edit_value(kind, value)
    };
    if pixels == 0.0 {
        return value;
    }
    let delta = pixels * if fine { 0.1 } else { 1.0 };
    let step = match param {
        Param::Length | Param::Bits | Param::Root | Param::Note | Param::Semitones => 0.2,
        Param::Ratio if kind != Kind::Compressor => 0.2,
        Param::Loop | Param::Freeze => 0.1,
        Param::Select if kind == Kind::Convert => 0.1,
        _ if parameter_scale(kind, param).is_some() => {
            if param == Param::Frequency && parameter_scale(kind, param) == Some(0.1) {
                0.012
            } else {
                0.025
            }
        }
        _ => (max - min) / 200.0,
    };
    // Check endpoints before conversion so huge drags cannot overflow and
    // always reach the exact bounds, despite logarithmic roundoff.
    let coordinate = parameter_coordinate(kind, param, value) + delta * step;
    if coordinate <= parameter_coordinate(kind, param, min) {
        return min;
    }
    if coordinate >= parameter_coordinate(kind, param, max) {
        return max;
    }
    let next = if matches!(
        param,
        Param::Time | Param::Attack | Param::Decay | Param::Release | Param::GrainSize
    ) {
        coordinate.exp_m1() * 0.01
    } else {
        match parameter_scale(kind, param) {
            Some(scale) => coordinate.sinh() * scale,
            None => coordinate,
        }
    };
    next.clamp(min, max)
}
fn parameter_fraction(kind: Kind, param: Param, value: f32) -> f32 {
    let range = param.edit_range(kind);
    let min = parameter_coordinate(kind, param, *range.start());
    let max = parameter_coordinate(kind, param, *range.end());
    let value = if value.is_nan() { 0.0 } else { value };
    ((parameter_coordinate(kind, param, value.clamp(*range.start(), *range.end())) - min)
        / (max - min))
        .clamp(0.0, 1.0)
}
fn pattern_range(mode: squigs::sequence::ValueMode) -> (f32, f32) {
    match mode {
        squigs::sequence::ValueMode::Raw => (-1.0, 1.0),
        squigs::sequence::ValueMode::Hz => (0.0, 1000.0),
        squigs::sequence::ValueMode::Notes => (36.0, 84.0),
    }
}
fn parse_canvas_number(text: &str) -> Option<f32> {
    let clean = text.trim().to_lowercase().replace(' ', "");
    for (suffix, multiplier) in [
        ("bpm", 1.0),
        ("khz", 1000.0),
        ("hz", 1.0),
        ("ms", 0.001),
        ("s", 1.0),
        ("%", 0.01),
    ] {
        if let Some(v) = clean.strip_suffix(suffix) {
            return v
                .parse::<f32>()
                .ok()
                .map(|v| v * multiplier)
                .filter(|v| v.is_finite());
        }
    }
    clean.parse::<f32>().ok().filter(|v| v.is_finite())
}
fn paint_scope(p: &egui::Painter, r: Rect, monitor: &squigs::audio::Monitor) {
    let cursor = monitor.cursor.load(Ordering::Acquire);
    let values: Vec<f32> = (0..squigs::audio::TRACE)
        .map(|i| {
            f32::from_bits(
                monitor.samples[(cursor + i) % squigs::audio::TRACE].load(Ordering::Relaxed),
            )
        })
        .collect();
    let min = values.iter().copied().fold(0.0f32, f32::min);
    let max = values.iter().copied().fold(0.0f32, f32::max);
    let span = (max - min).max(0.01);
    ink::dotted_grid(p, r, 6, 2, 1.0);
    let points = values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            Pos2::new(
                r.left() + r.width() * i as f32 / (values.len() - 1) as f32,
                r.bottom() - ((*v - min) / span).clamp(0.0, 1.0) * r.height(),
            )
        })
        .collect();
    p.add(egui::Shape::line(points, Stroke::new(1.7, color(MINT))));
    p.text(
        r.left_top() + Vec2::splat(3.0),
        Align2::LEFT_TOP,
        format!("{min:.3} … {max:.3}"),
        FontId::proportional(10.0),
        MUTED,
    );
}
fn scope_widget(ui: &mut egui::Ui, monitor: &squigs::audio::Monitor) {
    ui.separator();
    let port = monitor
        .output
        .load(Ordering::Relaxed)
        .min(parser::OUTPUTS - 1);
    let value = f32::from_bits(monitor.values[port].load(Ordering::Relaxed));
    ui.label(format!("Signal · {value:.4}"));
    let (r, _) = ui.allocate_exact_size(Vec2::new(300.0, 85.0), Sense::hover());
    paint_scope(ui.painter(), r, monitor);
    let mut stride = monitor.stride.load(Ordering::Relaxed);
    ui.horizontal(|ui| {
        for (label, n) in [("Fast", 1), ("Audio", 32), ("Motion", 256), ("Slow", 2048)] {
            ui.selectable_value(&mut stride, n, label);
        }
    });
    monitor.stride.store(stride, Ordering::Relaxed);
}
fn pattern_settings(ui: &mut egui::Ui, text: &mut String, m: &parser::Module) {
    use squigs::sequence::{write_pattern, ValueMode};
    ui.horizontal(|ui| {
        for (mode, label) in [
            (ValueMode::Raw, "Raw"),
            (ValueMode::Hz, "Hz"),
            (ValueMode::Notes, "Notes"),
        ] {
            if ui.selectable_label(m.pattern.mode == mode, label).clicked() {
                let mut pattern = (*m.pattern).clone();
                if m.kind != Kind::Quantizer {
                    for value in &mut pattern.values {
                        if m.pattern.mode == ValueMode::Notes && mode == ValueMode::Hz {
                            *value = squigs::sequence::hz(*value);
                        } else if m.pattern.mode == ValueMode::Hz && mode == ValueMode::Notes {
                            *value = 69.0 + 12.0 * ((*value).max(0.001) / 440.0).log2();
                        }
                    }
                    pattern.mode = mode;
                    write_pattern(
                        text,
                        &pattern,
                        if m.kind == Kind::Curve {
                            "POINTS"
                        } else {
                            "VALUES"
                        },
                    );
                }
                parser::set_parameter(text, &["MODE"], &format!("MODE {}", label.to_uppercase()));
            }
        }
    });
    if m.kind == Kind::Quantizer {
        ui.label("Raw: MIDI numbers → MIDI. Notes: MIDI → Hz. Hz: Hz → Hz.");
        ui.horizontal_wrapped(|ui| {
            for scale in ["CHROMATIC", "MAJOR", "MINOR", "PENTATONIC"] {
                if ui.button(scale).clicked() {
                    parser::set_parameter(text, &["SCALE"], &format!("SCALE {scale}"));
                }
            }
        });
        return;
    }
    if m.kind == Kind::Steps {
        ui.label(
            "Notes output Hz. Connect Value to oscillator Frequency using Replace base, amount 1.",
        );
        egui::CollapsingHeader::new("Per-step gates, chance, ratchets & glide").show(ui, |ui| {
            let mut pattern = (*m.pattern).clone();
            pattern.count = m.length.round().clamp(1.0, 32.0) as usize;
            let mut gates = false;
            let mut chance = false;
            let mut ratchets = false;
            let mut glide = false;
            for i in 0..pattern.count {
                ui.horizontal(|ui| {
                    ui.label(format!("{}", i + 1));
                    gates |= ui.checkbox(&mut pattern.enabled[i], "").changed();
                    chance |= ui
                        .add(
                            egui::DragValue::new(&mut pattern.probability[i])
                                .range(0.0..=1.0)
                                .speed(0.01)
                                .prefix("p "),
                        )
                        .changed();
                    ratchets |= ui
                        .add(
                            egui::DragValue::new(&mut pattern.ratchets[i])
                                .range(1..=8)
                                .prefix("×"),
                        )
                        .changed();
                    glide |= ui
                        .add(
                            egui::DragValue::new(&mut pattern.glide[i])
                                .range(0.0..=10.0)
                                .speed(0.01)
                                .suffix(" s"),
                        )
                        .changed();
                });
            }
            for (changed, key) in [
                (gates, "GATES"),
                (chance, "PROB"),
                (ratchets, "RATCHETS"),
                (glide, "GLIDES"),
            ] {
                if changed {
                    write_pattern(text, &pattern, key);
                }
            }
        });
    } else {
        let mut pattern = (*m.pattern).clone();
        if ui
            .add(egui::Slider::new(&mut pattern.count, 2..=256).text("Curve points"))
            .changed()
        {
            write_pattern(text, &pattern, "POINTS");
        }
        ui.label(
            "Draw inside the module. Position 0…1 scans one loop; values wrap outside that range.",
        );
    }
}

fn sketch_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("sketch".into()))
}
fn distance(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let d = b - a;
    let t = ((p - a).dot(d) / d.length_sq().max(0.001)).clamp(0.0, 1.0);
    p.distance(a + d * t)
}
fn rough_line(p: &egui::Painter, a: Pos2, b: Pos2, stroke: Stroke, seed: u64) {
    let d = b - a;
    let n = Vec2::new(-d.y, d.x).normalized();
    let wobble = if seed.is_multiple_of(2) { 0.8 } else { -0.65 };
    p.add(egui::Shape::line(
        vec![
            a,
            a + d * 0.32 + n * wobble,
            a + d * 0.73 - n * wobble * 0.5,
            b,
        ],
        stroke,
    ));
}
fn rough_rect(p: &egui::Painter, r: Rect, stroke: Stroke, _seed: u64) {
    let radius = (r.height() * 0.18).min(9.0).min(r.width() * 0.15);
    p.rect_stroke(r, radius, stroke, StrokeKind::Inside);
}
fn wire_curve(a: Pos2, b: Pos2, bend: f32, self_loop: bool, zoom: f32) -> Vec<Pos2> {
    let delta = b - a;
    let normal = Vec2::new(-delta.y, delta.x).normalized();
    let (c1, c2) = if self_loop {
        let extent = 100.0 * zoom + bend.abs();
        (a + Vec2::new(extent, 0.0), b + Vec2::new(0.0, -extent))
    } else if delta.x.abs() >= delta.y.abs() {
        (
            a + Vec2::new(delta.x * 0.48, 0.0) + normal * bend,
            b - Vec2::new(delta.x * 0.48, 0.0) + normal * bend,
        )
    } else {
        (
            a + Vec2::new(0.0, delta.y * 0.48) + normal * bend,
            b - Vec2::new(0.0, delta.y * 0.48) + normal * bend,
        )
    };
    (0..=48)
        .map(|i| {
            let t = i as f32 / 48.0;
            let u = 1.0 - t;
            (a.to_vec2() * u * u * u
                + c1.to_vec2() * 3.0 * u * u * t
                + c2.to_vec2() * 3.0 * u * t * t
                + b.to_vec2() * t * t * t)
                .to_pos2()
        })
        .collect()
}
fn paint_wire(p: &egui::Painter, points: &[Pos2], stroke: Stroke, dashed: bool, zoom: f32) {
    paint_wire_line(p, points, stroke, dashed, zoom);
    paint_wire_head(p, points, stroke, zoom);
}
/// The line at a distance from one, to its left or, negative, to its right.
fn beside(points: &[Pos2], distance: f32) -> Vec<Pos2> {
    (0..points.len())
        .map(|i| {
            let along = points[(i + 1).min(points.len() - 1)] - points[i.saturating_sub(1)];
            let along = along.normalized();
            points[i] + Vec2::new(-along.y, along.x) * distance
        })
        .collect()
}
fn paint_wire_line(p: &egui::Painter, points: &[Pos2], stroke: Stroke, dashed: bool, zoom: f32) {
    if dashed {
        let mut traveled = 0.0;
        let dash = 7.0 * zoom.sqrt();
        for pair in points.windows(2) {
            let delta = pair[1] - pair[0];
            let len = delta.length();
            let mut offset = 0.0;
            while offset < len {
                let phase = traveled % (dash * 2.0);
                let length = (if phase < dash {
                    dash - phase
                } else {
                    dash * 2.0 - phase
                })
                .min(len - offset)
                .max(0.001);
                if phase < dash {
                    p.line_segment(
                        [
                            pair[0] + delta * (offset / len),
                            pair[0] + delta * ((offset + length) / len),
                        ],
                        stroke,
                    );
                }
                offset += length;
                traveled += length;
            }
        }
    } else {
        p.add(egui::Shape::line(points.to_vec(), stroke));
    }
}
fn paint_wire_head(p: &egui::Painter, points: &[Pos2], stroke: Stroke, zoom: f32) {
    if points.len() < 2 {
        return;
    }
    let b = points[points.len() - 1];
    let a = points[points.len() - 2];
    let d = (b - a).normalized();
    let n = Vec2::new(-d.y, d.x);
    let length = 10.0 * zoom.sqrt();
    p.line_segment([b - d * length + n * length * 0.42, b], stroke);
    p.line_segment([b - d * length - n * length * 0.42, b], stroke);
}

fn draw_arrow(p: &egui::Painter, a: Pos2, b: Pos2, stroke: Stroke, zoom: f32, seed: u64) {
    if a.distance(b) < 2.0 {
        return;
    }
    rough_line(p, a, b, stroke, seed);
    let d = (b - a).normalized();
    let n = Vec2::new(-d.y, d.x);
    let length = 11.0 * zoom.sqrt();
    p.line_segment([b - d * length + n * length * 0.45, b], stroke);
    p.line_segment([b - d * length - n * length * 0.45, b], stroke);
}
/// The tools' icons for the title bar: one line weight on a 24-point grid, drawn at 18
/// points around `c`, with a soft fill of the same colour (two-tone).
fn tool_glyph(p: &egui::Painter, c: Pos2, tool: Tool, ink: Color32) {
    let k = 0.75;
    let at = |x: f32, y: f32| c + Vec2::new((x - 12.0) * k, (y - 12.0) * k);
    let s = Stroke::new(1.35, ink);
    let soft = ink.gamma_multiply(0.24);
    let line = |points: &[(f32, f32)]| {
        p.add(egui::Shape::line(
            points.iter().map(|&(x, y)| at(x, y)).collect(),
            s,
        ));
        // Round ends.
        for &(x, y) in [points[0], points[points.len() - 1]].iter() {
            p.circle_filled(at(x, y), s.width / 2.0, ink);
        }
    };
    let curve = |a: (f32, f32), b: (f32, f32), c2: (f32, f32), d: (f32, f32)| -> Vec<(f32, f32)> {
        (0..=16)
            .map(|i| {
                let t = i as f32 / 16.0;
                let u = 1.0 - t;
                (
                    u * u * u * a.0
                        + 3.0 * u * u * t * b.0
                        + 3.0 * u * t * t * c2.0
                        + t * t * t * d.0,
                    u * u * u * a.1
                        + 3.0 * u * u * t * b.1
                        + 3.0 * u * t * t * c2.1
                        + t * t * t * d.1,
                )
            })
            .collect()
    };
    match tool {
        Tool::Select => {
            let shape: Vec<Pos2> = [(5.5, 3.5), (18.5, 10.5), (12.9, 12.1), (10.5, 17.5)]
                .map(|(x, y)| at(x, y))
                .to_vec();
            p.add(egui::Shape::convex_polygon(
                shape.clone(),
                soft,
                Stroke::NONE,
            ));
            p.add(egui::Shape::closed_line(shape, s));
        }
        Tool::Hand => {
            for (x, top) in [(8.0, 8.0), (11.0, 5.0), (14.0, 5.5), (17.0, 8.5)] {
                line(&[(x, top), (x, 12.5)]);
            }
            let mut palm = vec![(5.0, 12.0)];
            palm.extend(curve((5.0, 12.0), (6.5, 16.0), (8.0, 20.0), (12.5, 20.0)));
            palm.extend(curve(
                (12.5, 20.0),
                (17.5, 20.0),
                (19.0, 16.0),
                (17.0, 12.5),
            ));
            line(&palm);
        }
        Tool::Rectangle => {
            let r = Rect::from_min_max(at(4.0, 5.5), at(20.0, 18.5));
            p.rect_filled(r, 2.5 * k, soft);
            p.rect_stroke(r, 2.5 * k, s, StrokeKind::Middle);
        }
        Tool::Arrow => {
            line(&curve((6.5, 17.5), (6.5, 11.0), (17.5, 13.0), (17.5, 6.5)));
            p.circle_filled(at(6.5, 18.0), 1.9 * k * 1.2, ink);
            p.circle_filled(at(17.5, 6.0), 1.9 * k * 1.2, ink);
        }
        Tool::Text => {
            p.rect_filled(Rect::from_min_max(at(5.5, 5.0), at(18.5, 7.0)), 0.0, soft);
            line(&[(5.5, 7.0), (5.5, 5.0), (18.5, 5.0), (18.5, 7.0)]);
            line(&[(12.0, 5.0), (12.0, 19.0)]);
            line(&[(9.5, 19.0), (14.5, 19.0)]);
        }
        Tool::Pencil => {
            let wave: Vec<(f32, f32)> = (0..=28)
                .map(|i| {
                    let t = i as f32 / 28.0;
                    (
                        3.5 + 17.0 * t,
                        12.0 - 3.6 * (t * std::f32::consts::TAU * 1.5).sin(),
                    )
                })
                .collect();
            line(&wave);
        }
        Tool::Line => line(&[(5.0, 19.0), (19.0, 5.0)]),
        Tool::Frame => {
            p.rect_filled(
                Rect::from_min_max(at(4.0, 4.0), at(20.0, 20.0)),
                1.5 * k,
                ink.gamma_multiply(0.14),
            );
            line(&[(4.0, 8.5), (4.0, 4.0), (8.5, 4.0)]);
            line(&[(15.5, 4.0), (20.0, 4.0), (20.0, 8.5)]);
            line(&[(20.0, 15.5), (20.0, 20.0), (15.5, 20.0)]);
            line(&[(8.5, 20.0), (4.0, 20.0), (4.0, 15.5)]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn shell_frame(editor: &mut Editor, size: Vec2, events: Vec<egui::Event>) -> egui::FullOutput {
        let ctx = editor.context.clone();
        ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                events,
                ..Default::default()
            },
            |ctx| {
                editor.titlebar(ctx);
                editor.sidebar_ui(ctx);
                editor.canvas_ui(ctx);
            },
        )
    }

    #[test]
    fn opened_sketches_ask_before_replacing_unsaved_work_and_skip_the_rest() {
        let dir = std::env::temp_dir().join(format!("squigs-open-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let paths: Vec<_> = ["a.squigs", "b.exaclibre", "c.squigs"]
            .iter()
            .map(|name| dir.join(name))
            .collect();
        let boards = [
            Project::sequencing_board(),
            Project::planning_board(),
            Project::empty(),
        ];
        for (path, board) in paths.iter().zip(&boards) {
            std::fs::write(path, serde_json::to_string(board).unwrap()).unwrap();
        }
        let mut e = Editor::create(egui::Context::default());
        let ctx = e.context.clone();
        let frame = |e: &mut Editor| {
            let _ = ctx.run(egui::RawInput::default(), |ctx| e.confirmation(ctx));
        };
        e.project = Project::empty();
        e.saved = e.project.clone();

        e.open_sketches(vec![]);
        assert!(e.confirm.is_none());
        e.open_sketches(paths.clone());
        frame(&mut e);
        assert_eq!(e.path.as_ref(), Some(&paths[0]));
        assert!(!e.project.elements.is_empty());
        assert_eq!(e.message, "Sketch opened. 2 other files were skipped.");

        // Unsaved changes: nothing is replaced until the prompt is answered.
        e.project = Project::default();
        let unsaved = e.project.clone();
        e.open_sketches(vec![paths[1].clone()]);
        frame(&mut e);
        assert!(matches!(e.confirm, Some(PendingAction::OpenDropped)));
        assert!(e.project == unsaved);
        e.saved = e.project.clone();
        frame(&mut e);
        assert!(e.confirm.is_none());
        assert_eq!(e.path.as_ref(), Some(&paths[1]));
        assert_eq!(e.message, "Sketch opened.");

        e.open_sketches(vec![dir.join("missing.squigs")]);
        frame(&mut e);
        assert_eq!(e.path.as_ref(), Some(&paths[1]));
        assert!(e.message.starts_with("Could not open"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sidebar_clicks_expand_switch_and_collapse_without_changing_the_patch() {
        let mut e = Editor::create(egui::Context::default());
        let project = e.project.clone();
        let graph = e.graph.clone();
        let size = Vec2::new(1280.0, 860.0);
        fn click(e: &mut Editor, size: Vec2, at: Pos2) {
            let press = vec![egui::Event::PointerMoved(at), button(at, true)];
            shell_frame(e, size, press);
            shell_frame(e, size, vec![button(at, false)]);
            shell_frame(e, size, vec![]);
        }
        fn center(e: &Editor, kind: &str, name: &str) -> Pos2 {
            let response = e.context.read_response(egui::Id::new((kind, name)));
            response.unwrap_or_else(|| panic!("{name}")).rect.center()
        }
        for _ in 0..2 {
            shell_frame(&mut e, size, vec![]);
        }
        assert!(e.sidebar == Some(SidebarTab::Modules));
        let open = e.canvas.left();
        for (kind, name, tab) in [
            ("menu-tab", "Library", SidebarTab::Library),
            ("menu-icon", "Settings", SidebarTab::Settings),
            ("menu-tab", "Projects", SidebarTab::Projects),
            ("menu-tab", "Projects", SidebarTab::Projects),
        ] {
            let at = center(&e, kind, name);
            click(&mut e, size, at);
            assert!(e.sidebar == Some(tab), "{name}");
        }
        let at = center(&e, "menu-icon", "Hide the menu");
        click(&mut e, size, at);
        assert!(e.sidebar.is_none());
        assert!(e.canvas.left() < open - 250.0);
        let at = center(&e, "menu-icon", "Show the menu");
        click(&mut e, size, at);
        assert!(
            e.sidebar == Some(SidebarTab::Projects),
            "The menu reopens on the last tab"
        );
        let at = center(&e, "menu-tab", "Modules");
        click(&mut e, size, at);
        // One category is open at a time, from the list at the bottom.
        let category = catalog::CATEGORIES[1];
        let row = |e: &Editor| {
            let id = egui::Id::new(("menu-row", ("category", category)));
            e.context.read_response(id).unwrap().rect.center()
        };
        let at = row(&e);
        click(&mut e, size, at);
        assert_eq!(e.current_group, Some(category));
        // Its title, now at the top, folds it again.
        let at = center(&e, "menu-group", category);
        click(&mut e, size, at);
        assert_eq!(e.current_group, None);
        e.sync_graph();
        assert_eq!(e.project, project);
        assert_eq!(e.graph, graph);
        assert!(!e.dirty());
    }

    #[test]
    fn a_module_row_places_its_module_as_one_undo_step() {
        let mut e = Editor::create(egui::Context::default());
        let size = Vec2::new(1280.0, 860.0);
        for _ in 0..2 {
            shell_frame(&mut e, size, vec![]);
        }
        let before = e.project.clone();
        let entry = catalog::MODULES
            .iter()
            .find(|m| m.category == catalog::CATEGORIES[0])
            .unwrap();
        let id = egui::Id::new(("menu-row", ("module", entry.code)));
        let at = e.context.read_response(id).unwrap().rect.center();
        shell_frame(
            &mut e,
            size,
            vec![egui::Event::PointerMoved(at), button(at, true)],
        );
        shell_frame(&mut e, size, vec![button(at, false)]);
        assert_eq!(e.project.elements.len(), before.elements.len() + 1);
        e.undo();
        assert_eq!(e.project, before);
    }

    #[test]
    fn menu_names_keep_only_abbreviations_in_capitals() {
        for (code, name) in [
            ("PIANO ROLL", "Piano roll"),
            ("TEXT FX", "Text FX"),
            ("LFO", "LFO"),
            ("GATELENGTH", "Gatelength"),
        ] {
            assert_eq!(plain_name(code), name);
        }
    }

    #[test]
    fn tools_and_transport_share_the_title_bar_without_overlapping() {
        for width in [760.0, 1280.0] {
            for sidebar in [None, Some(SidebarTab::Modules)] {
                let mut e = Editor::create(egui::Context::default());
                e.sidebar = sidebar;
                for _ in 0..3 {
                    shell_frame(&mut e, Vec2::new(width, 860.0), vec![]);
                }
                let rect = |id: egui::Id| e.context.read_response(id).unwrap().rect;
                let first = rect(egui::Id::new(("tool", "Select · V / 1")));
                let last = rect(egui::Id::new(("tool", "Frame · F / 8")));
                let ink = rect(egui::Id::new("ink-color"));
                let restart = rect(egui::Id::new("transport-restart"));
                for r in [first, last, ink, restart] {
                    assert!(r.top() >= 0.0 && r.bottom() <= TITLEBAR_HEIGHT, "{r:?}");
                }
                assert!(first.left() >= 86.0, "{first:?}");
                assert!(ink.right() < restart.left(), "{ink:?} {restart:?}");
                assert!(e.context.memory(|m| m.area_rect("tools").is_none()));
            }
        }
    }

    #[test]
    fn window_title_tracks_project_changes_and_save_state() {
        let mut e = Editor::create(egui::Context::default());
        let size = Vec2::new(1280.0, 860.0);
        shell_frame(&mut e, size, vec![]);
        assert_eq!(e.window_title, "Sequence sketches — Squigs");
        e.project.title = "My patch".into();
        shell_frame(&mut e, size, vec![]);
        assert_eq!(e.window_title, "My patch • — Squigs");
        e.saved = e.project.clone();
        shell_frame(&mut e, size, vec![]);
        assert_eq!(e.window_title, "My patch — Squigs");
    }

    #[test]
    fn ghost_controls_toggle_in_place_without_changing_sound() {
        let mut e = editor();
        e.project = Project::default();
        e.sync_graph();
        frame(&mut e, vec![]);
        let id = 4;
        let before = e.graph.clone();
        e.parameter_menu = Some(id);
        let a = e.ghost_rect(id, Param::Cutoff).unwrap();
        let b = e.ghost_rect(id, Param::Resonance).unwrap();
        e.toggle_parameter(id, Param::Cutoff);
        assert!(e.chip_rect(id, Param::Cutoff).is_none());
        assert_eq!(e.ghost_rect(id, Param::Cutoff).unwrap(), a);
        assert_eq!(e.chip_rect(id, Param::Resonance).unwrap(), b);
        e.sync_graph();
        assert_eq!(e.graph, before);
        e.toggle_parameter(id, Param::Cutoff);
        assert_eq!(e.chip_rect(id, Param::Cutoff).unwrap(), a);
    }
    #[test]
    fn shown_parameters_pack_against_module_and_gate_boxes_toggle() {
        let mut e = editor();
        e.project = Project::default();
        let id = 4;
        e.project.element_mut(id).unwrap().exposed = Some(vec![]);
        e.toggle_parameter(id, Param::Cutoff);
        let (at, size) = e.project.parameter_bounds(id, Param::Cutoff).unwrap();
        let Drawing::Rectangle { position, .. } = e.project.element(id).unwrap().drawing else {
            panic!()
        };
        // The last row stands just clear of the box.
        assert_eq!(at[1] + size[1], position[1] - squigs::model::PARAMETER_GAP);
        e.toggle_parameter(id, Param::Resonance);
        e.toggle_parameter(id, Param::Resonance);
        assert_eq!(
            e.project.parameter_bounds(id, Param::Cutoff).unwrap(),
            (at, size)
        );
        let id = e.project.add(
            Drawing::Rectangle {
                position: [100., 300.],
                size: [360., 170.],
                text: "STEPS".into(),
            },
            INK,
        );
        e.sync_graph();
        frame(&mut e, vec![]);
        let r = e.pattern_rect(id).unwrap();
        let cell = Editor::gate_cell(r, 8, 2).center();
        let ctx = e.context.clone();
        let before = e.project.clone();
        e.click(&ctx, e.world(cell));
        assert!(
            e.project
                .element(id)
                .unwrap()
                .module()
                .unwrap()
                .pattern
                .enabled[2]
        );
        e.click(&ctx, e.world(cell));
        assert!(
            !e.project
                .element(id)
                .unwrap()
                .module()
                .unwrap()
                .pattern
                .enabled[2]
        );
        e.undo();
        e.undo();
        assert_eq!(e.project, before);
    }
    #[test]
    fn plus_is_centered_and_clear_of_shown_and_ghost_controls() {
        let mut e = editor();
        let id = e.project.add(
            Drawing::Rectangle {
                position: [250., 300.],
                size: [140., 80.],
                text: "OSC".into(),
            },
            INK,
        );
        e.project.element_mut(id).unwrap().exposed = Some(vec![]);
        for menu in [None, Some(id)] {
            e.parameter_menu = menu;
            let element = e.project.element(id).unwrap();
            let plus = e.plus_position(element).unwrap();
            assert_eq!(plus.x, e.bounds(element).unwrap().center().x);
            assert_eq!(e.plus_hit(e.world(plus)), Some(id));
            if menu.is_some() {
                for p in Kind::Osc.parameters() {
                    assert!(plus.y < e.ghost_rect(id, *p).unwrap().top() - 10.);
                }
            }
        }
    }
    #[test]
    fn clock_inline_accepts_bpm_and_preserves_hertz_in_graph() {
        let mut e = editor();
        let ctx = e.context.clone();
        let id = e.project.add(
            Drawing::Rectangle {
                position: [100., 180.],
                size: module_size(Kind::Clock),
                text: "CLOCK\nBPM 120".into(),
            },
            INK,
        );
        e.sync_graph();
        let r = e.chip_rect(id, Param::Frequency).unwrap();
        e.click(&ctx, e.world(r.center()));
        assert_eq!(e.inline_edit.as_ref().unwrap().text, "120");
        e.inline_edit.as_mut().unwrap().text = "135.5 BPM".into();
        e.finish_inline();
        let m = e.project.element(id).unwrap().module().unwrap();
        assert!((m.frequency * 60. - 135.5).abs() < 0.001);
        assert_eq!(Param::Frequency.format_value(&m), "135.5 BPM");
        e.undo();
        assert_eq!(
            e.project.element(id).unwrap().module().unwrap().frequency,
            2.
        );
    }
    #[test]
    fn ui_control_click_drag_and_note_erase_are_undoable() {
        let mut e = editor();
        let ctx = e.context.clone();
        let id = e.project.add(
            Drawing::Rectangle {
                position: [100., 180.],
                size: module_size(Kind::Dc),
                text: "TOGGLE\nVALUE 0".into(),
            },
            INK,
        );
        e.sync_graph();
        let r = e.visual_rect(id).unwrap();
        e.click(&ctx, e.world(r.center()));
        assert_eq!(e.project.element(id).unwrap().module().unwrap().value, 1.);
        e.undo();
        assert_eq!(e.project.element(id).unwrap().module().unwrap().value, 0.);
        *e.project.element_mut(id).unwrap().text_mut().unwrap() = "FADER\nVALUE 0".into();
        drag(&mut e, r.center(), r.center_top());
        assert_eq!(e.project.element(id).unwrap().module().unwrap().value, 1.);
        let roll = e.project.add(
            Drawing::Rectangle {
                position: [300., 180.],
                size: module_size(Kind::PianoRoll),
                text: "PIANO ROLL\nNOTES\nROOT 48".into(),
            },
            INK,
        );
        let r = e.instrument_rect(roll).unwrap();
        let pos = r.center() + Vec2::new(3., 3.);
        e.click(&ctx, e.world(pos));
        assert_eq!(
            e.project
                .element(roll)
                .unwrap()
                .module()
                .unwrap()
                .roll
                .notes
                .len(),
            1
        );
        e.erase_roll(roll, pos);
        assert!(e
            .project
            .element(roll)
            .unwrap()
            .module()
            .unwrap()
            .roll
            .notes
            .is_empty());
        e.undo();
        assert_eq!(
            e.project
                .element(roll)
                .unwrap()
                .module()
                .unwrap()
                .roll
                .notes
                .len(),
            1
        );
    }
    #[test]
    fn piano_roll_canvas_add_move_resize_and_undo() {
        let mut e = editor();
        let ctx = e.context.clone();
        let id = e.project.add(
            Drawing::Rectangle {
                position: [100., 180.],
                size: module_size(Kind::PianoRoll),
                text: "PIANO ROLL\nNOTES\nLENGTH 16\nROOT 48".into(),
            },
            INK,
        );
        e.sync_graph();
        let r = e.instrument_rect(id).unwrap();
        let dx = r.width() / 16.;
        let dy = r.height() / 24.;
        let pos = Pos2::new(r.left() + dx * 2.5, r.bottom() - dy * 12.5);
        e.click(&ctx, e.world(pos));
        let note = e.project.element(id).unwrap().module().unwrap().roll.notes[0].clone();
        assert_eq!((note.start, note.length, note.pitch), (2, 1, 60));
        let start = Pos2::new(r.left() + dx * 3. - 2., pos.y);
        drag(&mut e, start, start + Vec2::new(dx * 2., 0.));
        assert_eq!(
            e.project.element(id).unwrap().module().unwrap().roll.notes[0].length,
            3
        );
        drag(&mut e, pos, pos + Vec2::new(dx, -dy * 2.));
        let n = e.project.element(id).unwrap().module().unwrap().roll.notes[0].clone();
        assert_eq!((n.start, n.length, n.pitch), (3, 3, 62));
        e.undo();
        let n = e.project.element(id).unwrap().module().unwrap().roll.notes[0].clone();
        assert_eq!((n.start, n.pitch), (2, 60));
        e.undo();
        assert_eq!(
            e.project.element(id).unwrap().module().unwrap().roll.notes[0].length,
            1
        );
        e.undo();
        assert!(e
            .project
            .element(id)
            .unwrap()
            .module()
            .unwrap()
            .roll
            .notes
            .is_empty());
    }
    #[test]
    fn piano_transpose_buttons_are_undoable_and_voice_ports_are_patchable() {
        let mut e = editor();
        let ctx = e.context.clone();
        let id = e.project.add(
            Drawing::Rectangle {
                position: [100., 180.],
                size: module_size(Kind::PianoRoll),
                text: "PIANO ROLL".into(),
            },
            INK,
        );
        e.sync_graph();
        let notes = e
            .project
            .element(id)
            .unwrap()
            .module()
            .unwrap()
            .roll
            .clone();
        // Click the +12 octave button, then the −1 semitone button.
        for x in [157., 73.] {
            let pos = e.screen([100. + x, 180. + 48.]);
            e.click(&ctx, e.world(pos));
        }
        let m = e.project.element(id).unwrap().module().unwrap();
        assert_eq!(m.semitones, 11.);
        assert_eq!(m.roll, notes);
        e.undo();
        assert_eq!(
            e.project.element(id).unwrap().module().unwrap().semitones,
            12.
        );
        e.undo();
        assert_eq!(
            e.project.element(id).unwrap().module().unwrap().semitones,
            0.
        );
        for ports in parser::VOICE_OUTPUTS {
            for output in ports {
                let pos = e.screen(e.project.output_position(id, output).unwrap());
                assert!(!e.instrument_rect(id).unwrap().contains(pos));
                assert_eq!(e.output_hit(pos), Some((id, output)));
            }
        }
    }
    #[test]
    fn keyboard_selection_preserves_playing_keys_and_pan_drag_is_undoable() {
        let mut e = editor();
        let ctx = e.context.clone();
        let keys = e.project.add(
            Drawing::Rectangle {
                position: [50., 100.],
                size: module_size(Kind::Keyboard),
                text: "KEYBOARD".into(),
            },
            INK,
        );
        let pan = e.project.add(
            Drawing::Rectangle {
                position: [650., 200.],
                size: module_size(Kind::Pan),
                text: "PAN".into(),
            },
            INK,
        );
        e.sync_graph();
        e.selection = [keys].into_iter().collect();
        let _ = ctx.run(
            egui::RawInput {
                events: vec![key_event(Key::A, egui::Modifiers::NONE, false)],
                ..Default::default()
            },
            |ctx| e.keyboard(ctx),
        );
        assert!(e.tool == Tool::Select);
        frame(&mut e, vec![]);
        let r = e.instrument_rect(pan).unwrap();
        drag(&mut e, r.center(), r.right_center());
        assert_eq!(e.project.element(pan).unwrap().module().unwrap().pan, 1.);
        e.undo();
        assert_eq!(e.project.element(pan).unwrap().module().unwrap().pan, 0.);
    }

    #[test]
    fn resonator_canvas_edits_tuning_level_and_decay_with_undo() {
        let mut e = editor();
        let id = e.project.add(
            Drawing::Rectangle {
                position: [100.0, 180.0],
                size: module_size(Kind::Modal),
                text: "MODAL".into(),
            },
            INK,
        );
        e.sync_graph();
        frame(&mut e, vec![]);
        let original = e.project.clone();
        let r = e.resonator_rect(id).unwrap();
        let at = Pos2::new(r.left() + (4.0_f32).log(64.0) * r.width(), r.top());
        assert_eq!(e.resonator_hit(at), Some((id, 0)));
        drag(
            &mut e,
            at,
            at + Vec2::new(r.width() / 6.0, r.height() * 0.3),
        );
        let m = e.project.element(id).unwrap().module().unwrap();
        assert!((m.modes[0].ratio - 2.0).abs() < 0.001);
        assert!((m.modes[0].level - 0.7).abs() < 0.001);
        assert_eq!(m.modes[1], squigs::resonator::default_modes()[1]);
        e.undo();
        assert_eq!(e.project, original);
        e.gesture = Some(Gesture::Resonator {
            id,
            index: 0,
            origin: at,
            original: squigs::resonator::default_modes()[0],
            decay: true,
            before: original.clone(),
        });
        e.update_drag(at - Vec2::new(0.0, r.height() * 0.25));
        e.end_drag(&e.context.clone());
        let m = e.project.element(id).unwrap().module().unwrap();
        assert!(m.modes[0].decay > 2.0);
        assert_eq!(m.modes[0].ratio, 1.0);
        assert_eq!(m.modes[0].level, 1.0);
        e.undo();
        assert_eq!(e.project, original);
    }

    #[test]
    fn visual_envelope_and_mixer_edits_are_undoable() {
        let mut e = editor();
        let env = e.project.add(
            Drawing::Rectangle {
                position: [80.0, 150.0],
                size: module_size(Kind::Adsr),
                text: "ADSR".into(),
            },
            INK,
        );
        let mix = e.project.add(
            Drawing::Rectangle {
                position: [500.0, 150.0],
                size: module_size(Kind::Mix),
                text: "MIX".into(),
            },
            INK,
        );
        e.sync_graph();
        frame(&mut e, vec![]);
        let original = e.project.clone();
        let r = e.visual_rect(env).unwrap();
        e.gesture = Some(Gesture::Visual {
            id: env,
            parameter: Param::Sustain,
            before: original.clone(),
        });
        e.update_drag(Pos2::new(r.center().x, r.top() + r.height() * 0.25));
        e.end_drag(&e.context.clone());
        assert!((e.project.element(env).unwrap().module().unwrap().sustain - 0.75).abs() < 1e-5);
        e.undo();
        assert_eq!(e.project, original);
        let r = e.visual_rect(mix).unwrap();
        e.update_visual(mix, Param::LevelB, Pos2::new(r.center().x, r.bottom()));
        assert_eq!(
            e.project.element(mix).unwrap().module().unwrap().level_b,
            -2.0
        );
        assert_eq!(Param::Position.edit_value(Kind::ImageFile, 100.0), 1.0);
        assert_eq!(Param::Formant.edit_value(Kind::Tts, -10.0), 0.25);
        assert_eq!(Param::Loop.edit_value(Kind::AudioFile, 0.8), 1.0);
    }

    fn frame(editor: &mut Editor, events: Vec<egui::Event>) {
        let ctx = editor.context.clone();
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 860.0))),
                events,
                ..Default::default()
            },
            |ctx| {
                editor.canvas_ui(ctx);
            },
        );
    }
    fn button(pos: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }
    fn editor() -> Editor {
        let mut editor = Editor::create(egui::Context::default());
        editor.project = Project::empty();
        editor.graph = Graph::default();
        editor.fitted = true;
        editor.pan = Vec2::ZERO;
        frame(&mut editor, vec![]);
        editor
    }
    fn drag(e: &mut Editor, a: Pos2, b: Pos2) {
        frame(e, vec![egui::Event::PointerMoved(a), button(a, true)]);
        frame(e, vec![egui::Event::PointerMoved(b)]);
        frame(e, vec![button(b, false)]);
    }
    fn key_event(key: Key, modifiers: egui::Modifiers, repeat: bool) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat,
            modifiers,
        }
    }

    fn editing_frame(editor: &mut Editor, events: Vec<egui::Event>) {
        let ctx = editor.context.clone();
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 860.0))),
                events,
                ..Default::default()
            },
            |ctx| {
                editor.keyboard(ctx);
                editor.canvas_ui(ctx);
                editor.inspector_ui(ctx);
            },
        );
    }

    #[test]
    fn enter_commits_last_typed_text_closes_inspector_and_records_undo() {
        let mut e = editor();
        let id = e.project.add(
            Drawing::Rectangle {
                position: [100.0, 100.0],
                size: [140.0, 80.0],
                text: String::new(),
            },
            INK,
        );
        let before = e.project.clone();
        e.edit_label(id);
        assert!(e.canvas_label);
        editing_frame(&mut e, vec![]);
        editing_frame(&mut e, vec![]);
        editing_frame(
            &mut e,
            vec![
                egui::Event::Text("OSC".into()),
                key_event(Key::Enter, egui::Modifiers::NONE, false),
            ],
        );
        assert!(e.inspector.is_none());
        assert!(!e.context.wants_keyboard_input());
        assert_eq!(
            e.project.element_mut(id).unwrap().text_mut().unwrap(),
            "OSC"
        );
        e.sync_graph();
        assert_eq!(e.graph.nodes.len(), 1);
        e.undo();
        assert_eq!(e.project, before);
    }

    #[test]
    fn shift_enter_adds_line_and_spaces_type_normally_in_text_editor() {
        let mut e = editor();
        let id = e.project.add(
            Drawing::Rectangle {
                position: [100.0, 100.0],
                size: [140.0, 80.0],
                text: String::new(),
            },
            INK,
        );
        e.edit_label(id);
        assert!(e.canvas_label);
        editing_frame(&mut e, vec![]);
        editing_frame(&mut e, vec![]);
        editing_frame(
            &mut e,
            vec![
                egui::Event::Text("OSC".into()),
                key_event(Key::Enter, egui::Modifiers::SHIFT, false),
                egui::Event::Text("220".into()),
            ],
        );
        assert_eq!(e.inspector, Some(id));
        assert_eq!(
            e.project.element_mut(id).unwrap().text_mut().unwrap(),
            "OSC\n220"
        );
        editing_frame(
            &mut e,
            vec![
                key_event(Key::Space, egui::Modifiers::NONE, false),
                egui::Event::Text(" ".into()),
            ],
        );
        editing_frame(
            &mut e,
            vec![
                key_event(Key::Space, egui::Modifiers::NONE, true),
                egui::Event::Text(" ".into()),
            ],
        );
        assert_eq!(
            e.project.element_mut(id).unwrap().text_mut().unwrap(),
            "OSC\n220  "
        );
        editing_frame(
            &mut e,
            vec![
                key_event(Key::Space, egui::Modifiers::SHIFT, false),
                egui::Event::Text(" ".into()),
                egui::Event::Text("Hz".into()),
            ],
        );
        assert_eq!(
            e.project.element_mut(id).unwrap().text_mut().unwrap(),
            "OSC\n220   Hz"
        );
    }

    #[test]
    fn live_media_drop_preserves_kind_routes_and_undo() {
        for kind in [Kind::Picture, Kind::TextFx] {
            let mut e = editor();
            e.project = squigs::live_media::demo_project();
            e.sync_graph();
            let id = e
                .project
                .elements
                .iter()
                .find(|e| e.module().is_some_and(|m| m.kind == kind))
                .unwrap()
                .id;
            let before = e.project.clone();
            let asset = squigs::media::Asset::from_bytes(
                "words.txt".into(),
                String::new(),
                b"changed source".to_vec(),
            )
            .unwrap();
            let point = e.world(e.bounds(e.project.element(id).unwrap()).unwrap().center());
            assert_eq!(e.audio_drop_target(point), Some(id));
            e.add_asset(asset, point, &e.context.clone());
            e.sync_graph();
            assert_eq!(e.project.element(id).unwrap().module().unwrap().kind, kind);
            assert_eq!(e.project.elements.len(), before.elements.len());
            assert!(e.graph.warnings.is_empty());
            let saved = project::decode(&serde_json::to_string(&e.project).unwrap()).unwrap();
            assert_eq!(saved.element(id).unwrap().module().unwrap().kind, kind);
            e.undo();
            assert_eq!(e.project, before);
        }
    }

    #[test]
    fn audio_drop_replaces_in_place_keeps_wires_and_is_undoable() {
        for label in ["AUDIO FILE", "SAMPLER", "GRANULAR"] {
            let mut e = editor();
            e.project = squigs::sampler::demo_project();
            let id = e
                .project
                .elements
                .iter()
                .find(|e| e.module().is_some_and(|m| m.kind == Kind::Sampler))
                .unwrap()
                .id;
            let text = e.project.element_mut(id).unwrap().text_mut().unwrap();
            *text = format!("{label}\nSPEED -0.5\nLOOP 1\nGAIN 0.6");
            e.sync_graph();
            let before = e.project.clone();
            let mut replacement = e.project.element(id).unwrap().asset.clone().unwrap();
            replacement.name = "Replacement.wav".into();
            // Different PCM and key, not just a different filename.
            let mut bytes = std::io::Cursor::new(Vec::new());
            {
                let mut writer = hound::WavWriter::new(
                    &mut bytes,
                    hound::WavSpec {
                        channels: 1,
                        sample_rate: 48000,
                        bits_per_sample: 16,
                        sample_format: hound::SampleFormat::Int,
                    },
                )
                .unwrap();
                for sample in [100_i16, 200, -100, -200] {
                    writer.write_sample(sample).unwrap();
                }
                writer.finalize().unwrap();
            }
            replacement = squigs::media::Asset::from_bytes(
                replacement.name,
                String::new(),
                bytes.into_inner(),
            )
            .unwrap();
            let point = e.world(e.bounds(e.project.element(id).unwrap()).unwrap().center());
            assert_eq!(e.audio_drop_target(point), Some(id));
            let ctx = e.context.clone();
            e.add_asset(replacement.clone(), point, &ctx);
            let mut expected = before.clone();
            expected.element_mut(id).unwrap().asset = Some(replacement);
            assert_eq!(e.project, expected); // includes IDs, all cables, controls and geometry
            let saved = serde_json::to_string(&e.project).unwrap();
            let restored = project::decode(&saved).unwrap();
            assert_eq!(restored, expected);
            assert_eq!(
                restored.element(id).unwrap().module().unwrap().kind,
                parser::parse(label).unwrap().kind
            );
            e.undo();
            assert_eq!(e.project, before);
            e.redo();
            assert_eq!(e.project, expected);
        }
    }

    #[test]
    fn every_catalog_parameter_has_usable_bounds_and_monotonic_controls() {
        let mut seen = std::collections::HashSet::new();
        let modules = squigs::catalog::MODULES
            .iter()
            .map(|entry| (entry.kind, entry.code))
            .chain([
                (Kind::ImageFile, "IMAGE FILE"),
                (Kind::AudioFile, "AUDIO FILE"),
                (Kind::TextFile, "TEXT FILE"),
                (Kind::ByteFile, "BINARY FILE"),
                (Kind::Tts, "TTS"),
            ]);
        for (kind, code) in modules {
            let module = parser::Module::new(kind);
            for &param in kind.parameters() {
                seen.insert(param);
                let range = param.edit_range(kind);
                let (min, max) = (*range.start(), *range.end());
                assert!(
                    min.is_finite() && max.is_finite() && min < max,
                    "{kind:?} {param:?}"
                );
                assert!(
                    range.contains(&param.value(&module)),
                    "default {kind:?} {param:?}"
                );
                assert_eq!(
                    parameter_fraction(kind, param, min),
                    0.0,
                    "{kind:?} {param:?}"
                );
                assert_eq!(
                    parameter_fraction(kind, param, max),
                    1.0,
                    "{kind:?} {param:?}"
                );
                for value in [
                    min,
                    min + (max - min) * 0.25,
                    (min + max) * 0.5,
                    min + (max - min) * 0.75,
                    max,
                ] {
                    let up = scrub_for_kind(kind, param, value, 10.0, false);
                    let down = scrub_for_kind(kind, param, value, -10.0, false);
                    assert!(range.contains(&up) && range.contains(&down));
                    assert!(up >= value && down <= value, "drag {kind:?} {param:?}");
                    assert!(
                        parameter_fraction(kind, param, up)
                            >= parameter_fraction(kind, param, down)
                    );
                    assert_eq!(scrub_for_kind(kind, param, value, 0.0, false), value);
                    let edited = param.edit_value(kind, value);
                    let mut text = code.to_string();
                    param.write(&mut text, edited);
                    let parsed = parser::parse(&text).unwrap();
                    assert!(
                        (param.value(&parsed) - edited).abs() <= 1e-5 * edited.abs().max(1.0),
                        "roundtrip {kind:?} {param:?}: {text}"
                    );
                }
                for value in [f32::NEG_INFINITY, f32::INFINITY, f32::NAN] {
                    assert!(range.contains(&param.edit_value(kind, value)));
                    assert!(parameter_fraction(kind, param, value).is_finite());
                }
                assert_eq!(
                    scrub_for_kind(kind, param, (min + max) * 0.5, -1.0e9, false),
                    min
                );
                assert_eq!(
                    scrub_for_kind(kind, param, (min + max) * 0.5, 1.0e9, false),
                    max
                );
            }
        }
        assert_eq!(
            seen.len(),
            parser::PARAMS,
            "audit must cover every parameter identity: {seen:?}"
        );
    }

    #[test]
    fn specialized_ranges_preserve_meaningful_signed_and_fractional_values() {
        assert!(scrub_for_kind(Kind::Compare, Param::Threshold, 0.0, -20.0, false) < 0.0);
        assert_eq!(Param::Ratio.edit_value(Kind::Compressor, 2.5), 2.5);
        assert_eq!(Param::Ratio.edit_value(Kind::Divider, 2.5), 3.0);
        assert_eq!(Param::Drive.edit_value(Kind::Drive, -5.0), 0.0);
        assert_eq!(Param::Speed.edit_value(Kind::Tts, -20.0), -8.0);
        assert_eq!(Param::Feedback.edit_value(Kind::Delay, 4.0), 1.0);
        assert_eq!(parameter_fraction(Kind::Mix, Param::LevelA, 0.0), 0.5);
        let mut compressor = parser::Module::new(Kind::Compressor);
        compressor.ratio = 2.5;
        assert_eq!(Param::Ratio.format_value(&compressor), "2.50:1");
    }

    #[test]
    fn frequency_controls_bound_drag_entry_labels_and_fill_consistently() {
        for (kind, label, min, max) in [
            (Kind::Clock, "CLOCK", 1.0 / 60.0, 10.0),
            (Kind::Steps, "STEPS", 0.0, 100.0),
            (Kind::PianoRoll, "PIANO ROLL", 0.0, 100.0),
            (Kind::Curve, "CURVE", 0.0, 100.0),
            (Kind::Osc, "OSC", 0.0, 20000.0),
            (Kind::Lfo, "LFO", 0.0, 20000.0),
        ] {
            for fine in [false, true] {
                assert_eq!(
                    scrub_for_kind(kind, Param::Frequency, 2.0, -100000.0, fine),
                    min
                );
                assert_eq!(
                    scrub_for_kind(kind, Param::Frequency, 2.0, 100000.0, fine),
                    max
                );
            }
            assert_eq!(Param::Frequency.edit_value(kind, -579.0), min);
            assert_eq!(Param::Frequency.edit_value(kind, 1.0e6), max);
            for alias in ["FREQ -579", "RATE -579", "-579 Hz", "BPM -84.9"] {
                let module = parser::parse(&format!("{label}\n{alias}")).unwrap();
                assert_eq!(module.kind, kind);
                assert_eq!(module.frequency, min);
            }
            assert_eq!(parameter_fraction(kind, Param::Frequency, min), 0.0);
            assert_eq!(parameter_fraction(kind, Param::Frequency, max), 1.0);
        }
        assert_eq!(Param::Direction.edit_value(Kind::Steps, -50.0), -1.0);
        assert_eq!(Param::ClockInput.edit_value(Kind::Steps, -50.0), 0.0);
        assert_eq!(Param::Speed.edit_value(Kind::AudioFile, -2.0), -2.0);
        assert_eq!(Param::Amplitude.edit_value(Kind::Gain, -2.0), -2.0);
    }

    #[test]
    fn parameter_drag_is_wide_reversible_zoom_independent_and_fine_continuous() {
        assert!(scrub_for_kind(Kind::Osc, Param::Attack, 0.005, 100.0, false) > 0.15);
        assert!(scrub_for_kind(Kind::Osc, Param::Frequency, 220.0, 100.0, false) > 2000.0);
        assert!((scrub_for_kind(Kind::Osc, Param::Mix, 0.0, 200.0, false) - 1.0).abs() < 1e-6);
        let up = scrub_for_kind(Kind::Osc, Param::Frequency, 220.0, 40.0, false);
        assert!(
            (scrub_for_kind(Kind::Osc, Param::Frequency, up, -40.0, false) - 220.0).abs() < 0.001
        );
        assert_eq!(
            scrub_for_kind(Kind::Osc, Param::Frequency, up, 0.0, true),
            up
        );
        let fine = scrub_for_kind(Kind::Osc, Param::Attack, 0.005, 100.0, true);
        assert!(fine < 0.01 && fine > 0.005);
        let mut e = editor();
        e.project = Project::default();
        e.sync_graph();
        let initial = e.project.clone();
        let mut results = Vec::new();
        for zoom in [0.5, 1.5] {
            e.project = initial.clone();
            e.zoom = zoom;
            e.sync_graph();
            let start = e.chip_rect(4, Param::Cutoff).unwrap().center();
            e.begin_drag(&e.context.clone(), start);
            e.update_drag(start + Vec2::new(50.0, 0.0));
            e.end_drag(&e.context.clone());
            results.push(e.project.clone());
        }
        assert_eq!(results[0], results[1]);
    }
    #[test]
    fn canvas_parameter_scrub_and_inline_units_are_undoable_without_inspector() {
        let mut e = editor();
        e.project = Project::default();
        e.sync_graph();
        frame(&mut e, vec![]);
        let start = e.chip_rect(4, Param::Cutoff).unwrap().center();
        let before = e.project.clone();
        drag(&mut e, start, start + Vec2::new(50.0, 0.0));
        let Drawing::Rectangle { text, .. } = &e.project.element(4).unwrap().drawing else {
            panic!()
        };
        let m = parser::parse(text).unwrap();
        assert!(m.cutoff > 800.0);
        assert!(e.inspector.is_none());
        e.undo();
        assert_eq!(e.project, before);
        e.begin_inline(4, InlineTarget::Parameter(Param::Cutoff));
        e.inline_edit.as_mut().unwrap().text = "1.2 kHz".into();
        e.finish_inline();
        let Drawing::Rectangle { text, .. } = &e.project.element(4).unwrap().drawing else {
            panic!()
        };
        assert_eq!(parser::parse(text).unwrap().cutoff, 1200.0);
        assert!(e.inspector.is_none());
        e.undo();
        assert_eq!(e.project, before);
    }
    #[test]
    fn double_click_parameter_accepts_keyboard_entry_and_escape_cancels() {
        fn ui(e: &mut Editor, events: Vec<egui::Event>) {
            let ctx = e.context.clone();
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 860.0))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    e.keyboard(ctx);
                    e.canvas_ui(ctx);
                    e.inline_ui(ctx);
                },
            );
        }
        fn key(key: Key) -> egui::Event {
            egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }
        }
        let mut e = editor();
        e.project = Project::default();
        e.sync_graph();
        ui(&mut e, vec![]);
        let chip = e.chip_rect(4, Param::Cutoff).unwrap().center();
        for _ in 0..2 {
            ui(
                &mut e,
                vec![egui::Event::PointerMoved(chip), button(chip, true)],
            );
            ui(&mut e, vec![button(chip, false)]);
        }
        assert!(e.inline_edit.is_some());
        assert!(e.inspector.is_none());
        ui(&mut e, vec![egui::Event::Text("1.2 kHz".into())]);
        ui(&mut e, vec![key(Key::Enter)]);
        assert!(e.inline_edit.is_none());
        let m = parser::parse(e.project.element_mut(4).unwrap().text_mut().unwrap()).unwrap();
        assert_eq!(m.cutoff, 1200.0);
        let before = e.project.clone();
        e.begin_inline(4, InlineTarget::Parameter(Param::Cutoff));
        ui(&mut e, vec![]);
        ui(&mut e, vec![egui::Event::Text("900".into())]);
        ui(&mut e, vec![key(Key::Escape)]);
        assert!(e.inline_edit.is_none());
        assert_eq!(e.project, before);
    }
    #[test]
    fn named_gate_and_trigger_ports_can_be_patched_and_repatched() {
        let mut e = editor();
        let source = e.project.add(
            Drawing::Rectangle {
                position: [100.0, 300.0],
                size: [360.0, 170.0],
                text: "STEPS".into(),
            },
            INK,
        );
        let target = e.project.add(
            Drawing::Rectangle {
                position: [700.0, 400.0],
                size: [150.0, 90.0],
                text: "ADSR".into(),
            },
            INK,
        );
        e.sync_graph();
        frame(&mut e, vec![]);
        let gate = e.screen(e.project.output_position(source, Output::Gate).unwrap());
        let to = e.chip_rect(target, Param::Gate).unwrap().center();
        drag(&mut e, gate, to);
        e.sync_graph();
        let wire = e.project.elements.last().unwrap().id;
        assert_eq!(e.graph.edges.last().unwrap().output, Output::Gate);
        e.tool = Tool::Select;
        e.selection = [wire].into_iter().collect();
        let trigger = e.screen(e.project.output_position(source, Output::Trigger).unwrap());
        drag(&mut e, gate, trigger);
        e.sync_graph();
        assert_eq!(e.graph.edges.last().unwrap().output, Output::Trigger);
        let loaded = project::decode(&serde_json::to_string(&e.project).unwrap()).unwrap();
        assert_eq!(loaded, e.project);
    }
    #[test]
    fn drawing_curve_and_step_bars_updates_the_saved_pattern_in_one_undo_step() {
        let mut e = editor();
        let id = e.project.add(
            Drawing::Rectangle {
                position: [100.0, 250.0],
                size: [300.0, 150.0],
                text: "CURVE\nPOINTS 0 0 0 0 0 0 0 0".into(),
            },
            INK,
        );
        e.sync_graph();
        frame(&mut e, vec![]);
        let before = e.project.clone();
        let r = e.pattern_rect(id).unwrap();
        drag(
            &mut e,
            r.left_bottom() - Vec2::new(-1.0, 1.0),
            r.right_top() + Vec2::new(-1.0, 1.0),
        );
        let Drawing::Rectangle { text, .. } = &e.project.element(id).unwrap().drawing else {
            panic!()
        };
        let m = parser::parse(text).unwrap();
        assert!(
            m.pattern.count == 256 && m.pattern.values[1] < -0.5 && m.pattern.values[254] > 0.5
        );
        assert!(e.inspector.is_none());
        e.undo();
        assert_eq!(e.project, before);
    }
    /// The whole lesson, with nothing but the keys and drags it asks for.
    #[test]
    fn the_lesson_can_be_followed_with_mouse_and_keys() {
        use squigs::lesson;
        fn press(e: &mut Editor, key: Key) {
            let event = key_event(key, egui::Modifiers::NONE, false);
            let ctx = e.context.clone();
            let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 860.0));
            let input = egui::RawInput {
                screen_rect: Some(screen),
                events: vec![event],
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                e.keyboard(ctx);
                e.canvas_ui(ctx);
            });
        }
        fn step(e: &mut Editor) -> usize {
            e.sync_graph();
            frame(e, vec![]);
            let ctx = e.context.clone();
            let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 860.0));
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                e.canvas_ui(ctx);
                e.lesson_ui(ctx);
            });
            e.lesson.unwrap()
        }
        let mut e = editor();
        e.project = lesson::sketch();
        e.lesson = Some(0);
        e.fitted = false;
        assert_eq!(step(&mut e), 0);
        frame(&mut e, vec![]);
        let at = |e: &Editor, x: f32, y: f32| e.screen([x, y]);
        let rect = |e: &Editor, id: Id| e.bounds(e.project.element(id).unwrap()).unwrap();
        // Room to draw above the card.
        assert!(at(&e, 100.0, 230.0).y < e.canvas.bottom() - 160.0);
        let out = e.graph.nodes[0].id;

        press(&mut e, Key::P);
        let points: Vec<Pos2> = (0..30)
            .map(|i| at(&e, 100.0 + 6.0 * i as f32, 100.0 + (i * i % 50) as f32))
            .collect();
        frame(
            &mut e,
            vec![
                egui::Event::PointerMoved(points[0]),
                button(points[0], true),
            ],
        );
        for p in &points {
            frame(&mut e, vec![egui::Event::PointerMoved(*p)]);
        }
        frame(&mut e, vec![button(points[29], false)]);
        assert_eq!(step(&mut e), 1);
        let line = e.project.elements.last().unwrap().id;

        press(&mut e, Key::A);
        let target = rect(&e, out).center();
        drag(&mut e, points[10], target);
        assert_eq!(step(&mut e), 2);
        e.playing = true;
        assert_eq!(step(&mut e), 3);
        e.playing = false;

        press(&mut e, Key::L);
        let (a, b) = (at(&e, 100.0, 230.0), at(&e, 300.0, 230.0));
        drag(&mut e, a, b);
        assert_eq!(step(&mut e), 3);
        let fader = e.project.elements.last().unwrap().id;
        press(&mut e, Key::A);
        let chip = e.chip_rect(line, Param::Frequency).unwrap().center();
        drag(&mut e, a + (b - a) * 0.3, chip);
        assert_eq!(step(&mut e), 4);

        press(&mut e, Key::V);
        e.selection.clear();
        let dot = e.fader_dot(e.project.element(fader).unwrap()).unwrap();
        drag(&mut e, dot, a + (b - a) * 0.8);
        assert_eq!(step(&mut e), 5);

        press(&mut e, Key::R);
        let (a, b) = (at(&e, 480.0, 80.0), at(&e, 620.0, 180.0));
        drag(&mut e, a, b);
        let boxed = *e.selection.iter().next().unwrap();
        *e.project.element_mut(boxed).unwrap().text_mut().unwrap() = "REVERB".into();
        e.close_inspector();
        assert_eq!(step(&mut e), 6);
        press(&mut e, Key::A);
        let middle = rect(&e, boxed).center();
        drag(&mut e, points[10], middle);
        press(&mut e, Key::A);
        drag(&mut e, middle, target);
        assert_eq!(step(&mut e), lesson::STEPS.len());
        assert!(e.graph.warnings.is_empty());
    }
    #[test]
    fn stereo_cables_are_drawn_as_two_lines() {
        fn lines(e: &mut Editor) -> usize {
            e.sync_graph();
            let ctx = e.context.clone();
            let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 860.0));
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| e.canvas_ui(ctx));
            let shapes = output.shapes.iter();
            shapes
                .filter(|s| matches!(&s.shape, egui::Shape::Path(p) if !p.closed))
                .count()
        }
        let mut e = editor();
        e.project = squigs::recipes::assemble(
            &[
                ("OSC", 0.0, 0.0),
                ("PAN", 1.0, 0.0),
                ("CHORUS", 2.0, 0.0),
                ("OUT", 3.0, 0.0),
            ],
            &[
                squigs::recipes::audio(0, 1),
                squigs::recipes::audio(1, 2),
                squigs::recipes::audio(2, 3),
            ],
        );
        let stereo = lines(&mut e);
        assert_eq!(e.graph.edges.iter().filter(|edge| edge.stereo).count(), 2);
        for element in &mut e.project.elements {
            element.stereo = false;
        }
        assert_eq!(stereo, lines(&mut e) + 2);
        let points = [Pos2::ZERO, Pos2::new(10.0, 0.0), Pos2::new(10.0, 10.0)];
        for (a, b) in beside(&points, 2.0).iter().zip(beside(&points, -2.0)) {
            assert!((a.distance(b) - 4.0).abs() < 0.01);
        }
    }
    #[test]
    fn output_dot_patches_parameter_chips_then_repatches_and_undoes() {
        let mut e = editor();
        e.project = Project::default();
        e.sync_graph();
        frame(&mut e, vec![]);
        let source = e
            .bounds(e.project.element(3).unwrap())
            .unwrap()
            .right_center();
        let cutoff = e.chip_rect(4, Param::Cutoff).unwrap().center();
        e.tool = Tool::Select;
        drag(&mut e, source, cutoff);
        e.sync_graph();
        let wire = e.project.elements.last().unwrap().id;
        let edge = e.graph.edges.iter().find(|edge| edge.id == wire).unwrap();
        assert_eq!(edge.parameter, Some(Param::Cutoff));
        assert_eq!(edge.gain, 1000.0);
        let original = e.project.clone();
        let endpoint = *e
            .wire_points(e.project.element(wire).unwrap())
            .last()
            .unwrap();
        let resonance = e.chip_rect(4, Param::Resonance).unwrap().center();
        e.tool = Tool::Select;
        e.selection = [wire].into_iter().collect();
        drag(&mut e, endpoint, resonance);
        e.sync_graph();
        assert_eq!(
            e.graph
                .edges
                .iter()
                .find(|edge| edge.id == wire)
                .unwrap()
                .parameter,
            Some(Param::Resonance)
        );
        assert_eq!(
            project::decode(&serde_json::to_string(&e.project).unwrap()).unwrap(),
            e.project
        );
        e.undo();
        assert_eq!(e.project, original);
        // Port attachment survives module translation and edits to text order.
        let before = e.wire_points(e.project.element(wire).unwrap());
        e.project.element_mut(4).unwrap().translate([30.0, 20.0]);
        *e.project.element_mut(4).unwrap().text_mut().unwrap() = "LOWPASS\nQ 2\nCUTOFF 1200".into();
        let after = e.wire_points(e.project.element(wire).unwrap());
        assert_eq!(
            *after.last().unwrap() - *before.last().unwrap(),
            Vec2::new(30.0, 20.0)
        );
    }
    #[test]
    fn clicking_a_parameter_box_edits_that_parameter() {
        let mut e = editor();
        e.project = Project::default();
        e.sync_graph();
        let target = e.chip_rect(4, Param::Resonance).unwrap().center();
        let ctx = e.context.clone();
        e.click(&ctx, e.world(target));
        assert_eq!(e.inspector, None);
        assert!(e.selection.contains(&4));
        assert!(!e.focus_text);
    }
    #[test]
    fn cables_activate_a_scribble_and_undo_brings_the_drawing_back() {
        let mut e = editor();
        let points = (0..60).map(|i| [100.0 + i as f32 * 3.0, 300.0 - (i % 20) as f32]);
        e.project.add(
            Drawing::Freehand {
                points: points.collect(),
            },
            INK,
        );
        e.project.add(
            Drawing::Rectangle {
                position: [500.0, 260.0],
                size: [150.0, 80.0],
                text: "OUT".into(),
            },
            INK,
        );
        e.sync_graph();
        let original = e.project.clone();
        e.tool = Tool::Arrow;
        let (a, b) = (e.screen([160.0, 300.0]), e.screen([575.0, 300.0]));
        drag(&mut e, a, b);
        e.sync_graph();
        assert_eq!(
            e.project.element(1).unwrap().role(),
            squigs::lines::Role::Wave
        );
        assert!(e.graph.nodes.iter().any(|n| n.id == 1));
        // Its output dot starts another cable, and its parameters can be reached.
        let dot = e.project.output_position(1, Output::Main).unwrap();
        assert_eq!(e.output_hit(e.screen(dot)), Some((1, Output::Main)));
        assert!(e.chip_rect(1, Param::Frequency).is_some());
        e.undo();
        e.sync_graph();
        assert_eq!(e.project.elements, original.elements);
        assert!(e.graph.nodes.iter().all(|n| n.id != 1));
        e.redo();
        e.sync_graph();
        assert_eq!(
            e.project.element(1).unwrap().role(),
            squigs::lines::Role::Wave
        );
    }

    #[test]
    fn a_cable_turns_a_line_into_a_fader_that_can_be_dragged_and_undone() {
        let mut e = editor();
        e.project.add(
            Drawing::Line {
                from: [100.0, 200.0],
                to: [300.0, 200.0],
            },
            INK,
        );
        e.project.add(
            Drawing::Rectangle {
                position: [500.0, 160.0],
                size: [150.0, 80.0],
                text: "GAIN".into(),
            },
            INK,
        );
        e.saved = e.project.clone();
        e.sync_graph();
        let original = e.project.clone();
        // Decoration still moves like a drawing.
        assert!(e.visual_hit(e.screen([200.0, 200.0])).is_none());
        e.tool = Tool::Arrow;
        let (a, b) = (e.screen([150.0, 200.0]), e.screen([575.0, 200.0]));
        drag(&mut e, a, b);
        e.sync_graph();
        e.tool = Tool::Select;
        assert_eq!(
            e.project.element(1).unwrap().role(),
            squigs::lines::Role::Fader
        );
        assert_eq!(e.graph.edges.len(), 1);
        let dot = e.fader_dot(e.project.element(1).unwrap()).unwrap();
        assert_eq!(dot, e.screen([200.0, 200.0]));
        let end = e.screen([250.0, 230.0]);
        drag(&mut e, dot, end);
        e.sync_graph();
        let value = e.project.element(1).unwrap().module().unwrap().value;
        assert!((value - 0.75).abs() < 0.001, "{value}");
        let connected = e.project.clone();
        e.undo();
        assert_eq!(e.project.element(1).unwrap().module().unwrap().value, 0.5);
        e.undo();
        e.sync_graph();
        assert_eq!(e.project.elements, original.elements);
        e.redo();
        e.redo();
        assert_eq!(e.project, connected);
        // Deleting the cable makes it decoration again.
        e.selection = [3].into_iter().collect();
        e.delete();
        e.sync_graph();
        assert_eq!(
            e.project.element(1).unwrap().role(),
            squigs::lines::Role::Decoration
        );
    }

    #[test]
    fn recipes_are_inserted_wired_in_free_space_and_undone_in_one_step() {
        let mut e = editor();
        e.project = Project::sequencing_board();
        e.saved = e.project.clone();
        let original = e.project.clone();
        for (title, _) in catalog::RECIPES {
            e.insert_recipe(title, Some([400.0, 450.0]));
        }
        assert_eq!(
            e.project.elements[..original.elements.len()],
            original.elements
        );
        let graph = Graph::from_project(&e.project);
        assert!(graph.warnings.is_empty());
        let boxes: Vec<_> = e
            .project
            .elements
            .iter()
            .filter_map(|e| match &e.drawing {
                Drawing::Rectangle { position, size, .. } => Some(Rect::from_min_size(
                    Pos2::from(*position),
                    Vec2::from(*size),
                )),
                _ => None,
            })
            .collect();
        for (i, a) in boxes.iter().enumerate() {
            assert!(boxes[..i].iter().all(|b| !a.intersects(*b)), "{a:?}");
        }
        for _ in catalog::RECIPES {
            e.undo();
        }
        assert_eq!(e.project, original);
    }

    #[test]
    fn catalog_placement_creates_real_modules_and_is_undoable() {
        let mut e = editor();
        for entry in catalog::MODULES {
            e.place_module(entry);
        }
        assert_eq!(e.graph.nodes.len(), catalog::MODULES.len());
        assert_eq!(e.project.elements.len(), catalog::MODULES.len());
        e.undo();
        e.sync_graph();
        assert_eq!(e.graph.nodes.len(), catalog::MODULES.len() - 1);
        e.redo();
        e.sync_graph();
        assert_eq!(e.graph.nodes.len(), catalog::MODULES.len());
        assert_eq!(
            project::decode(&serde_json::to_string(&e.project).unwrap()).unwrap(),
            e.project
        );
    }
    #[test]
    fn curved_self_loops_are_visible_selectable_and_serialized() {
        let mut e = editor();
        e.project = Project::default();
        e.sync_graph();
        let id = e.project.add(
            Drawing::Arrow {
                from: Endpoint {
                    output: squigs::parser::Output::Main,
                    parameter: None,
                    position: [0.0; 2],
                    attached: Some(4),
                },
                to: Endpoint {
                    output: squigs::parser::Output::Main,
                    parameter: None,
                    position: [0.0; 2],
                    attached: Some(4),
                },
            },
            INK,
        );
        e.sync_graph();
        let points = e.wire_points(e.project.element(id).unwrap());
        assert!(points[0].distance(points[48]) > 50.0);
        assert!(Rect::from_points(&points).width() > 100.0);
        assert_eq!(e.hit(e.world(points[24])), Some(id));
        e.selection.insert(id);
        let ctx = e.context.clone();
        e.begin_drag(&ctx, points[24]);
        e.update_drag(points[24] + Vec2::new(50.0, 50.0));
        e.end_drag(&ctx);
        assert_ne!(e.project.element(id).unwrap().bend, 0.0);
        let restored = project::decode(&serde_json::to_string(&e.project).unwrap()).unwrap();
        assert_eq!(restored, e.project);
    }
    #[test]
    fn canvas_gestures_create_move_connect_and_undo() {
        let mut e = editor();
        e.tool = Tool::Rectangle;
        drag(&mut e, Pos2::new(100.0, 180.0), Pos2::new(270.0, 310.0));
        assert_eq!(
            e.project.elements.len(),
            1,
            "rectangle drag must create a drawing"
        );
        let first = e.project.elements[0].id;
        *e.project.element_mut(first).unwrap().text_mut().unwrap() = "OSC".into();
        e.close_inspector();
        e.tool = Tool::Select;
        drag(&mut e, Pos2::new(180.0, 240.0), Pos2::new(220.0, 280.0));
        assert_eq!(
            e.project.element(first).unwrap().center(),
            Some([225.0, 285.0])
        );
        e.undo();
        assert_eq!(
            e.project.element(first).unwrap().center(),
            Some([185.0, 245.0])
        );
        e.tool = Tool::Rectangle;
        drag(&mut e, Pos2::new(450.0, 180.0), Pos2::new(620.0, 310.0));
        let second = e.project.elements.last().unwrap().id;
        *e.project.element_mut(second).unwrap().text_mut().unwrap() = "OUT".into();
        e.close_inspector();
        e.tool = Tool::Arrow;
        drag(&mut e, Pos2::new(200.0, 240.0), Pos2::new(500.0, 240.0));
        let g = Graph::from_project(&e.project);
        assert_eq!(g.nodes.len(), 2);
        assert_eq!(g.edges.len(), 1);
        let old = e.project.clone();
        e.selection = [first, second].into_iter().collect();
        let ctx = e.context.clone();
        e.copy(&ctx, false);
        e.paste(&ctx, None);
        assert_eq!(Graph::from_project(&e.project).edges.len(), 2);
        e.undo();
        assert_eq!(e.project, old);
    }
    #[test]
    fn canvas_accepts_coalesced_drag_events() {
        let mut e = editor();
        e.tool = Tool::Rectangle;
        let a = Pos2::new(100.0, 180.0);
        let b = Pos2::new(270.0, 310.0);
        frame(&mut e, vec![egui::Event::PointerMoved(a), button(a, true)]);
        frame(&mut e, vec![egui::Event::PointerMoved(b), button(b, false)]);
        assert_eq!(e.project.elements.len(), 1);
        assert_eq!(e.project.elements[0].center(), Some([185.0, 245.0]));
    }

    #[test]
    fn canvas_captures_final_pointer_position_on_release() {
        let mut e = editor();
        e.tool = Tool::Rectangle;
        let a = Pos2::new(100.0, 180.0);
        let b = Pos2::new(270.0, 310.0);
        frame(&mut e, vec![egui::Event::PointerMoved(a), button(a, true)]);
        frame(
            &mut e,
            vec![egui::Event::PointerMoved(Pos2::new(120.0, 200.0))],
        );
        frame(&mut e, vec![egui::Event::PointerMoved(b), button(b, false)]);
        assert_eq!(e.project.elements[0].center(), Some([185.0, 245.0]));
    }
}

/// A bundled PNG as a texture.
fn png_texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> egui::TextureHandle {
    let icon = eframe::icon_data::from_png_bytes(bytes).expect("bundled picture");
    ctx.load_texture(
        name,
        egui::ColorImage::from_rgba_unmultiplied(
            [icon.width as usize, icon.height as usize],
            &icon.rgba,
        ),
        egui::TextureOptions::LINEAR,
    )
}

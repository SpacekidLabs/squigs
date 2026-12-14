//! The left menu: one panel, its tabs, and the rows every tab is made of.
use super::*;

pub(super) const ROW: f32 = 28.0;
/// The pill behind a chosen or hovered row.
pub(super) const PILL: Color32 = Color32::from_rgba_premultiplied(41, 38, 54, 255);
const PILL_HOT: Color32 = Color32::from_rgb(34, 33, 43);
/// Behind what is open or chosen in the menu.
pub(super) const BAND: Color32 = Color32::from_rgb(36, 38, 46);
/// The menu's own background, a step up from the canvas.
pub(super) const SIDE: Color32 = Color32::from_rgb(21, 22, 25);
const EDGE: Color32 = Color32::from_rgb(50, 52, 60);
const FAINT_TEXT: Color32 = Color32::from_rgb(107, 111, 128);
const RAIL: f32 = 56.0;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Icon {
    Plus,
    Search,
    Clear,
    Open,
    Closed,
    Settings,
    Panel,
    Board,
    Recipe,
    File,
    Folder,
    Back,
    Forward,
    Up,
    More,
    Book,
    Keys,
}

fn icon(p: &egui::Painter, c: Pos2, icon: Icon, ink: Color32) {
    let s = Stroke::new(1.3, ink);
    let at = |x: f32, y: f32| c + Vec2::new(x, y);
    let line = |points: &[(f32, f32)]| {
        p.add(egui::Shape::line(
            points.iter().map(|&(x, y)| at(x, y)).collect(),
            s,
        ));
    };
    match icon {
        Icon::Plus => {
            line(&[(-4.5, 0.0), (4.5, 0.0)]);
            line(&[(0.0, -4.5), (0.0, 4.5)]);
        }
        Icon::Search => {
            p.circle_stroke(at(-1.0, -1.0), 4.5, s);
            line(&[(2.3, 2.3), (6.0, 6.0)]);
        }
        Icon::Clear => {
            line(&[(-3.5, -3.5), (3.5, 3.5)]);
            line(&[(3.5, -3.5), (-3.5, 3.5)]);
        }
        Icon::Open => line(&[(-4.0, -2.0), (0.0, 2.0), (4.0, -2.0)]),
        Icon::Closed => line(&[(-2.0, -4.0), (2.0, 0.0), (-2.0, 4.0)]),
        Icon::Back => line(&[(2.5, -5.0), (-2.5, 0.0), (2.5, 5.0)]),
        Icon::Forward => line(&[(-2.5, -5.0), (2.5, 0.0), (-2.5, 5.0)]),
        Icon::Up => {
            line(&[(0.0, 5.5), (0.0, -5.0)]);
            line(&[(-4.5, -0.5), (0.0, -5.0), (4.5, -0.5)]);
        }
        Icon::More => {
            for x in [-5.0, 0.0, 5.0] {
                p.circle_filled(at(x, 0.0), 1.4, ink);
            }
        }
        // Two sliders.
        Icon::Settings => {
            for (y, knob) in [(-3.5, 2.5), (3.5, -2.5)] {
                line(&[(-7.0, y), (knob - 2.2, y)]);
                line(&[(knob + 2.2, y), (7.0, y)]);
                p.circle_stroke(at(knob, y), 2.2, s);
            }
        }
        Icon::Panel => {
            let r = Rect::from_center_size(c, Vec2::new(15.0, 13.0));
            p.rect_stroke(r, 2.5, s, StrokeKind::Middle);
            line(&[(-2.5, -6.5), (-2.5, 6.5)]);
        }
        Icon::Board => {
            for x in [-3.5, 3.5] {
                for y in [-3.5, 3.5] {
                    p.rect_stroke(
                        Rect::from_center_size(at(x, y), Vec2::splat(4.5)),
                        1.0,
                        s,
                        StrokeKind::Middle,
                    );
                }
            }
        }
        // Two boxes and a cable.
        Icon::Recipe => {
            for x in [-5.0, 5.0] {
                p.rect_stroke(
                    Rect::from_center_size(at(x, 0.0), Vec2::new(4.5, 6.0)),
                    1.0,
                    s,
                    StrokeKind::Middle,
                );
            }
            line(&[(-2.7, 0.0), (2.7, 0.0)]);
        }
        Icon::File => {
            p.add(egui::Shape::closed_line(
                [
                    (-4.5, -6.0),
                    (1.0, -6.0),
                    (4.5, -2.5),
                    (4.5, 6.0),
                    (-4.5, 6.0),
                ]
                .map(|(x, y)| at(x, y))
                .to_vec(),
                s,
            ));
            line(&[(1.0, -6.0), (1.0, -2.5), (4.5, -2.5)]);
        }
        Icon::Book => {
            line(&[(0.0, -4.5), (0.0, 6.0)]);
            p.add(egui::Shape::closed_line(
                [
                    (0.0, -4.5),
                    (-2.0, -6.0),
                    (-7.0, -6.0),
                    (-7.0, 4.5),
                    (-2.0, 4.5),
                    (0.0, 6.0),
                ]
                .map(|(x, y)| at(x, y))
                .to_vec(),
                s,
            ));
            p.add(egui::Shape::closed_line(
                [
                    (0.0, -4.5),
                    (2.0, -6.0),
                    (7.0, -6.0),
                    (7.0, 4.5),
                    (2.0, 4.5),
                    (0.0, 6.0),
                ]
                .map(|(x, y)| at(x, y))
                .to_vec(),
                s,
            ));
        }
        Icon::Keys => {
            p.rect_stroke(
                Rect::from_center_size(c, Vec2::new(16.0, 11.0)),
                2.0,
                s,
                StrokeKind::Middle,
            );
            for x in [-4.0, 0.0, 4.0] {
                p.circle_filled(at(x, -1.5), 0.9, ink);
            }
            line(&[(-3.5, 2.5), (3.5, 2.5)]);
        }
        Icon::Folder => {
            p.add(egui::Shape::closed_line(
                [
                    (-6.5, -5.0),
                    (-1.5, -5.0),
                    (0.5, -3.0),
                    (6.5, -3.0),
                    (6.5, 5.0),
                    (-6.5, 5.0),
                ]
                .map(|(x, y)| at(x, y))
                .to_vec(),
                s,
            ));
        }
    }
}

/// The short name of a module category, for the menu.
pub(super) fn short_category(name: &str) -> &str {
    match name {
        "Sequencing & timing" => "Timing",
        "Math & inspection" => "Math",
        "Shaping & effects" => "Shaping",
        "Control & movement" => "Control",
        "Utilities & output" => "Output",
        other => other,
    }
}

/// A small drawing for each module category, in a 20-point square around `c`.
fn category_glyph(p: &egui::Painter, c: Pos2, category: &str, ink: Color32) {
    let s = Stroke::new(1.3, ink);
    let pts = |list: &[(f32, f32)]| -> Vec<Pos2> {
        list.iter()
            .map(|&(x, y)| c + Vec2::new((x - 10.0) * 0.68, (y - 10.0) * 0.68))
            .collect()
    };
    let wave = |phase: f32, amp: f32| -> Vec<Pos2> {
        (0..=24)
            .map(|i| {
                let t = i as f32 / 24.0;
                (
                    2.0 + 16.0 * t,
                    10.0 - amp * (t * std::f32::consts::TAU + phase).sin(),
                )
            })
            .map(|(x, y)| c + Vec2::new((x - 10.0) * 0.68, (y - 10.0) * 0.68))
            .collect()
    };
    let shape = match category {
        "Sequencing & timing" => pts(&[
            (2.0, 15.0),
            (5.0, 15.0),
            (5.0, 11.0),
            (9.0, 11.0),
            (9.0, 15.0),
            (12.0, 15.0),
            (12.0, 6.0),
            (15.0, 6.0),
            (15.0, 15.0),
            (18.0, 15.0),
        ]),
        "Math & inspection" => pts(&[
            (14.0, 4.0),
            (6.0, 4.0),
            (11.0, 10.0),
            (6.0, 16.0),
            (14.0, 16.0),
        ]),
        "Sources" => wave(0.0, 5.0),
        "Filters" => pts(&[
            (2.0, 7.0),
            (9.0, 7.0),
            (12.0, 7.5),
            (14.0, 10.0),
            (16.0, 15.0),
            (18.0, 17.0),
        ]),
        "Shaping & effects" => pts(&[
            (2.0, 14.0),
            (6.0, 6.0),
            (10.0, 14.0),
            (14.0, 6.0),
            (18.0, 14.0),
        ]),
        "Control & movement" => pts(&[
            (2.0, 14.0),
            (5.0, 14.0),
            (8.0, 6.0),
            (12.0, 6.0),
            (15.0, 14.0),
            (18.0, 14.0),
        ]),
        "Utilities & output" => {
            p.add(egui::Shape::closed_line(
                pts(&[
                    (3.0, 8.0),
                    (7.0, 8.0),
                    (11.0, 4.5),
                    (11.0, 15.5),
                    (7.0, 12.0),
                    (3.0, 12.0),
                ]),
                s,
            ));
            pts(&[(14.0, 7.0), (15.5, 10.0), (14.0, 13.0)])
        }
        _ => pts(&[(4.0, 10.0), (16.0, 10.0)]),
    };
    p.add(egui::Shape::line(shape, s));
}

fn one_line(text: &str, size: f32, ink: Color32, width: f32) -> egui::text::LayoutJob {
    let mut job =
        egui::text::LayoutJob::simple_singleline(text.into(), FontId::proportional(size), ink);
    job.wrap.max_width = width.max(1.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job
}

/// A small grey title over a part of a tab, like a Mac sidebar's. With `open`, it folds
/// what is under it and shows its arrow on hover.
pub(super) fn section(
    ui: &mut egui::Ui,
    title: &str,
    salt: impl std::hash::Hash,
    open: Option<bool>,
) -> egui::Response {
    ui.add_space(6.0);
    let (_, rect) = ui.allocate_space(Vec2::new(ui.available_width(), 24.0));
    let sense = if open.is_some() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, egui::Id::new(salt), sense);
    response.widget_info(|| match open {
        Some(open) => {
            egui::WidgetInfo::selected(egui::WidgetType::CollapsingHeader, true, open, title)
        }
        None => egui::WidgetInfo::labeled(egui::WidgetType::Label, true, title),
    });
    let hot = response.hovered() || response.has_focus();
    let p = ui.painter();
    p.text(
        Pos2::new(rect.left() + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(11.0),
        if hot {
            color(INK)
        } else {
            Color32::from_rgb(111, 115, 133)
        },
    );
    if let Some(open) = open.filter(|_| hot) {
        icon(
            p,
            Pos2::new(rect.right() - 12.0, rect.center().y),
            if open { Icon::Open } else { Icon::Closed },
            MUTED,
        );
    }
    response
}

/// A line in the menu: the whole width is the button.
#[derive(Clone, Copy)]
pub(super) struct Row<'a> {
    pub text: &'a str,
    pub icon: Option<Icon>,
    /// At the right. Shown on hover, or always when it is a shortcut.
    pub detail: &'a str,
    pub shortcut: &'a str,
    /// Shown at the right on hover.
    pub action: Option<Icon>,
    pub selected: bool,
    pub drag: bool,
    /// Always shown at the right, quieter than the name.
    pub tag: &'a str,
    /// A module category whose small drawing goes before the name.
    pub glyph: Option<&'a str>,
}
impl<'a> Row<'a> {
    pub fn new(text: &'a str) -> Self {
        Self {
            text,
            icon: None,
            detail: "",
            shortcut: "",
            action: None,
            selected: false,
            drag: false,
            tag: "",
            glyph: None,
        }
    }
    pub fn show(self, ui: &mut egui::Ui, salt: impl std::hash::Hash) -> egui::Response {
        let (_, rect) = ui.allocate_space(Vec2::new(ui.available_width(), ROW));
        let sense = if self.drag {
            Sense::click_and_drag()
        } else {
            Sense::click()
        };
        let response = ui.interact(rect, egui::Id::new(("menu-row", salt)), sense);
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::Button,
                ui.is_enabled(),
                self.selected,
                self.text,
            )
        });
        if !ui.is_rect_visible(rect) {
            return response;
        }
        let hot = response.hovered() || response.has_focus();
        let p = ui.painter();
        if self.selected {
            p.rect_filled(rect, 6.0, PILL);
        } else if hot {
            p.rect_filled(rect, 6.0, PILL_HOT);
        }
        let mut left = rect.left() + 8.0;
        let mut right = rect.right() - 10.0;
        if let Some(g) = self.glyph {
            category_glyph(
                p,
                Pos2::new(left + 7.0, rect.center().y),
                g,
                if self.selected || hot {
                    ACCENT
                } else {
                    Color32::from_rgb(127, 131, 150)
                },
            );
            left += 24.0;
        }
        if let Some(i) = self.icon {
            icon(
                p,
                Pos2::new(left + 7.0, rect.center().y),
                i,
                if hot { color(INK) } else { MUTED },
            );
            left += 24.0;
        }
        if let Some(i) = self.action.filter(|_| hot) {
            icon(p, Pos2::new(right - 5.0, rect.center().y), i, ACCENT);
            right -= 20.0;
        }
        if !self.shortcut.is_empty() {
            let galley = p.layout_job(one_line(self.shortcut, 11.5, MUTED, right - left));
            right -= galley.size().x;
            p.galley(
                Pos2::new(right, rect.center().y - galley.size().y / 2.0),
                galley,
                MUTED,
            );
            right -= 12.0;
        }
        if !self.tag.is_empty() && !hot {
            let galley = p.layout_job(one_line(self.tag, 11.0, FAINT_TEXT, 90.0));
            right -= galley.size().x;
            p.galley(
                Pos2::new(right, rect.center().y - galley.size().y / 2.0),
                galley,
                FAINT_TEXT,
            );
            right -= 10.0;
        }
        let ink = if self.selected || hot {
            Color32::WHITE
        } else {
            Color32::from_rgb(201, 203, 214)
        };
        let galley = p.layout_job(one_line(self.text, 13.0, ink, right - left));
        let text_right = left + galley.size().x + 14.0;
        p.galley(
            Pos2::new(left, rect.center().y - galley.size().y / 2.0),
            galley,
            ink,
        );
        let detail = if hot && !self.tag.is_empty() {
            self.tag
        } else {
            self.detail
        };
        if hot && !detail.is_empty() && right - text_right > 40.0 {
            let galley = p.layout_job(one_line(detail, 11.5, MUTED, right - text_right));
            p.galley(
                Pos2::new(
                    right - galley.size().x,
                    rect.center().y - galley.size().y / 2.0,
                ),
                galley,
                MUTED,
            );
        }
        response
    }
}

pub(super) fn icon_button(
    ui: &mut egui::Ui,
    i: Icon,
    label: &str,
    selected: bool,
) -> egui::Response {
    let (_, rect) = ui.allocate_space(Vec2::splat(28.0));
    icon_button_at(ui, rect, i, label, selected)
}
pub(super) fn icon_button_at(
    ui: &egui::Ui,
    rect: Rect,
    i: Icon,
    label: &str,
    selected: bool,
) -> egui::Response {
    let sense = if ui.is_enabled() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, egui::Id::new(("menu-icon", label)), sense);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), selected, label)
    });
    let hot = ui.is_enabled() && (response.hovered() || response.has_focus());
    if selected || hot {
        ui.painter().rect_filled(rect, 6.0, PANEL);
    }
    let ink = if selected {
        ACCENT
    } else if hot {
        color(INK)
    } else {
        MUTED
    };
    icon(ui.painter(), rect.center(), i, ink);
    response.on_hover_text(label)
}

pub(super) fn search_field(ui: &mut egui::Ui, text: &mut String, hint: &str) {
    // Placed by hand: a row of widgets could ask for more than the panel and widen it.
    let (_, rect) = ui.allocate_space(Vec2::new(ui.available_width(), 32.0));
    ui.painter()
        .rect_filled(rect, 8.0, Color32::from_rgb(27, 28, 33));
    let middle = rect.center().y;
    icon(
        ui.painter(),
        Pos2::new(rect.left() + 15.0, middle),
        Icon::Search,
        MUTED,
    );
    let field = Rect::from_min_max(
        Pos2::new(rect.left() + 28.0, rect.top() + 6.0),
        Pos2::new(rect.right() - 30.0, rect.bottom() - 6.0),
    );
    ui.put(
        field,
        egui::TextEdit::singleline(text)
            .id_salt(hint)
            .frame(false)
            .margin(Vec2::ZERO)
            .vertical_align(egui::Align::Center)
            .hint_text(hint)
            .desired_width(field.width()),
    );
    if !text.is_empty() {
        let clear =
            Rect::from_center_size(Pos2::new(rect.right() - 15.0, middle), Vec2::splat(20.0));
        if icon_button_at(ui, clear, Icon::Clear, "Clear search", false).clicked() {
            text.clear();
        }
    }
}

/// Lines text and controls up with the text of rows.
pub(super) fn inset<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(8, 0))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            add(ui)
        })
        .inner
}
/// The small heading above a part of a tab.
pub(super) fn heading(ui: &mut egui::Ui, text: &str) {
    inset(ui, |ui| {
        ui.label(egui::RichText::new(text).size(11.5).color(MUTED));
    });
}

/// Help beside the menu, so it doesn't cover the rows below.
pub(super) fn help_beside(ui: &egui::Ui, response: &egui::Response, text: &str) {
    const REST: f32 = 0.4;
    if !response.hovered() || ui.input(|i| i.pointer.any_down()) {
        return;
    }
    let rested = ui.input(|i| i.pointer.time_since_last_movement());
    if rested < REST {
        let left = std::time::Duration::from_secs_f32(REST - rested);
        ui.ctx().request_repaint_after(left);
    } else {
        let at = Pos2::new(ui.clip_rect().right() + 24.0, response.rect.top());
        let id = response.id.with("help");
        egui::show_tooltip_at(ui.ctx(), ui.layer_id(), id, at, |ui| {
            ui.set_max_width(360.0);
            ui.label(text);
        });
    }
}

/// Names are capitals on the canvas; in the menu only abbreviations are.
pub(super) fn plain_name(code: &str) -> String {
    const KEEP: &[&str] = &[
        "TTS", "LPG", "APF", "LPF", "HPF", "BPF", "OSC", "LFO", "OUT", "ADSR", "DC", "DCBLOCK",
        "VCA", "FX", "GENDY",
    ];
    let words: Vec<String> = code
        .split(' ')
        .enumerate()
        .map(|(i, word)| {
            if KEEP.contains(&word) {
                return word.to_owned();
            }
            let lower = word.to_lowercase();
            let mut letters = lower.chars();
            match letters.next() {
                Some(first) if i == 0 => first.to_uppercase().chain(letters).collect(),
                _ => lower,
            }
        })
        .collect();
    words.join(" ")
}

impl Editor {
    fn show_tab(&mut self, tab: SidebarTab) {
        self.finish_inline();
        self.close_inspector();
        self.gesture = None;
        self.sidebar = Some(tab);
        self.last_sidebar = tab;
    }
    pub(super) fn show_sidebar(&mut self) {
        self.show_tab(self.last_sidebar);
    }
    fn hide_sidebar(&mut self) {
        self.finish_inline();
        self.close_inspector();
        self.gesture = None;
        self.sidebar = None;
        self.library.stop_audio();
    }
    /// A section title that folds what is under it. True while open.
    pub(super) fn group(&mut self, ui: &mut egui::Ui, name: &'static str, searching: bool) -> bool {
        let open = searching || self.open_groups.contains(name);
        if section(
            ui,
            &name.replace(" & ", " and "),
            ("menu-group", name),
            Some(open),
        )
        .clicked()
            && !searching
            && !self.open_groups.remove(name)
        {
            self.open_groups.insert(name);
        }
        open
    }
    pub(super) fn sidebar_ui(&mut self, ctx: &egui::Context) {
        let Some(tab) = self.sidebar else {
            return;
        };
        egui::SidePanel::left("sidebar")
            .default_width(300.0)
            .min_width(280.0)
            .max_width(420.0)
            .resizable(true)
            .frame(egui::Frame::new().fill(SIDE))
            .show(ctx, |ui| {
                let full = ui.max_rect();
                self.rail_ui(ui, full, tab);
                let content = Rect::from_min_max(
                    Pos2::new(full.left() + RAIL + 10.0, full.top()),
                    Pos2::new(full.right() - 10.0, full.bottom()),
                );
                let mut ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(content)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                ui.set_clip_rect(content.expand2(Vec2::new(4.0, 0.0)));
                // Rows sit against each other; a tab adds its own gaps.
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.add_space(12.0);
                match tab {
                    SidebarTab::Modules => self.modules_ui(&mut ui, ctx),
                    SidebarTab::Library => self.library_ui(&mut ui, ctx),
                    SidebarTab::Projects => self.projects_ui(&mut ui, ctx),
                    SidebarTab::Settings => self.settings_ui(&mut ui),
                }
            });
    }
    /// The column of tabs at the left of the menu.
    fn rail_ui(&mut self, ui: &mut egui::Ui, full: Rect, current: SidebarTab) {
        let rail = Rect::from_min_max(full.min, Pos2::new(full.left() + RAIL, full.bottom()));
        ui.painter()
            .vline(rail.right() - 0.5, rail.y_range(), Stroke::new(1.0, EDGE));
        for (i, (tab, glyph)) in [
            (SidebarTab::Modules, Icon::Board),
            (SidebarTab::Library, Icon::Book),
            (SidebarTab::Projects, Icon::Folder),
        ]
        .into_iter()
        .enumerate()
        {
            let r = Rect::from_min_size(
                Pos2::new(rail.left() + 4.0, rail.top() + 10.0 + i as f32 * 54.0),
                Vec2::new(RAIL - 8.0, 48.0),
            );
            let response = ui.interact(r, egui::Id::new(("menu-tab", tab.label())), Sense::click());
            let selected = tab == current;
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::SelectableLabel,
                    true,
                    selected,
                    tab.label(),
                )
            });
            let hot = response.hovered() || response.has_focus();
            let p = ui.painter();
            if selected {
                p.rect_filled(r, 9.0, BAND);
            } else if hot {
                p.rect_filled(r, 9.0, Color32::from_rgb(30, 32, 38));
            }
            let ink = if selected {
                Color32::WHITE
            } else if hot {
                color(INK)
            } else {
                MUTED
            };
            icon(p, r.center() - Vec2::new(0.0, 7.0), glyph, ink);
            p.text(
                r.center_bottom() - Vec2::new(0.0, 6.0),
                Align2::CENTER_BOTTOM,
                tab.label(),
                FontId::proportional(9.5),
                ink,
            );
            if response.clicked() && !selected {
                self.show_tab(tab);
            }
        }
        let side = Vec2::splat(32.0);
        let x = rail.center().x;
        let cheats = Rect::from_center_size(Pos2::new(x, rail.bottom() - 98.0), side);
        let settings = Rect::from_center_size(Pos2::new(x, rail.bottom() - 60.0), side);
        let hide = Rect::from_center_size(Pos2::new(x, rail.bottom() - 22.0), side);
        if icon_button_at(ui, cheats, Icon::Keys, "Cheatsheet · F1", self.help).clicked() {
            self.help = true;
            self.reference_tab = 1;
        }
        let selected = current == SidebarTab::Settings;
        if icon_button_at(ui, settings, Icon::Settings, "Settings", selected).clicked() && !selected
        {
            self.show_tab(SidebarTab::Settings);
        }
        if icon_button_at(ui, hide, Icon::Panel, "Hide the menu", false).clicked() {
            self.hide_sidebar();
        }
    }
}

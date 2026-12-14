//! The "Ink" look for modules that draw their own design (round 9, A): thin lines straight
//! on the canvas, dotted grids, one mint trace, lilac only for "where you are", and muted
//! captions under the drawing.
use super::*;

/// Dotted grid lines and the faint baseline.
pub(super) const GRID: Color32 = Color32::from_rgb(52, 55, 64);
/// Rests, empty cells and other things that are there but off.
pub(super) const FAINT: Color32 = Color32::from_rgb(74, 77, 89);

/// A dotted line, like the grid in the mockups.
pub(super) fn dotted(p: &egui::Painter, a: Pos2, b: Pos2, zoom: f32) {
    p.extend(egui::Shape::dashed_line(
        &[a, b],
        Stroke::new(1.0, GRID),
        1.2 * zoom.max(0.5),
        3.8 * zoom.max(0.5),
    ));
}

/// Dotted lines splitting `r` into `cols` × `rows`, without the outer edge.
pub(super) fn dotted_grid(p: &egui::Painter, r: Rect, cols: usize, rows: usize, zoom: f32) {
    for i in 1..cols {
        let x = r.left() + r.width() * i as f32 / cols as f32;
        dotted(p, Pos2::new(x, r.top()), Pos2::new(x, r.bottom()), zoom);
    }
    for j in 1..rows {
        let y = r.top() + r.height() * j as f32 / rows as f32;
        dotted(p, Pos2::new(r.left(), y), Pos2::new(r.right(), y), zoom);
    }
}

/// A toggle cell (gate grids, step rows): an outline, a mint dot when on, lilac when it's
/// the step that's playing.
pub(super) fn cell(p: &egui::Painter, r: Rect, on: bool, now: bool, number: usize, zoom: f32) {
    p.rect_stroke(
        r,
        4.0 * zoom,
        Stroke::new(if now { 1.6 } else { 1.0 }, if now { ACCENT } else { GRID }),
        StrokeKind::Inside,
    );
    let radius = (r.width().min(r.height()) * 0.26).max(2.0);
    if on {
        p.circle_filled(r.center(), radius, if now { ACCENT } else { color(MINT) });
    } else if r.width() > 18.0 * zoom && r.height() > 18.0 * zoom {
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            number.to_string(),
            FontId::proportional(9.5 * zoom),
            FAINT,
        );
    }
}

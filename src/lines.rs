//! Drawn lines that carry sound. A line is decoration until a cable joins it to a
//! module; what it becomes is stored with it, so a saved sketch needs no rules to play.
use crate::{
    model::{Drawing, Element, Id, Point, Project},
    parser::Param,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    #[default]
    Decoration,
    /// A straight line: a dot on it sets a value.
    Fader,
}
impl Role {
    /// The module name its settings start with.
    fn code(self) -> &'static str {
        match self {
            Self::Decoration => "",
            Self::Fader => "FADER",
        }
    }
    /// What the canvas calls it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Decoration => "decoration",
            Self::Fader => "fader",
        }
    }
    fn exposed(self) -> Vec<Param> {
        vec![]
    }
}

/// What a line is while connected, and its settings.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Line {
    #[serde(default)]
    pub role: Role,
    /// Module name and parameter lines, as in a box.
    #[serde(default)]
    pub text: String,
}

impl Element {
    pub fn is_line(&self) -> bool {
        matches!(
            self.drawing,
            Drawing::Line { .. } | Drawing::Freehand { .. }
        )
    }
    pub fn role(&self) -> Role {
        self.line.as_ref().map(|l| l.role).unwrap_or_default()
    }
    /// The area of a box, or of a line that sounds: ports and parameters sit around it.
    pub fn frame(&self) -> Option<(Point, Point)> {
        const MARGIN: f32 = 14.0;
        let points: &[Point] = match &self.drawing {
            Drawing::Rectangle { position, size, .. } => return Some((*position, *size)),
            Drawing::Line { from, to } => &[*from, *to],
            Drawing::Freehand { points } => points,
            _ => return None,
        };
        if self.role() == Role::Decoration || points.is_empty() {
            return None;
        }
        let mut low = points[0];
        let mut high = points[0];
        for p in points {
            for axis in 0..2 {
                low[axis] = low[axis].min(p[axis]);
                high[axis] = high[axis].max(p[axis]);
            }
        }
        Some((
            [low[0] - MARGIN, low[1] - MARGIN],
            [
                high[0] - low[0] + 2.0 * MARGIN,
                high[1] - low[1] + 2.0 * MARGIN,
            ],
        ))
    }
    /// Where a fader's value runs from and to: upwards, or to the right for lines
    /// closer to level, whichever way they were drawn.
    pub fn fader_ends(&self) -> Option<(Point, Point)> {
        let Drawing::Line { from, to } = &self.drawing else {
            return None;
        };
        let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
        let forward = if dx.abs() >= dy.abs() {
            dx >= 0.0
        } else {
            dy < 0.0
        };
        Some(if forward { (*from, *to) } else { (*to, *from) })
    }
}

impl Project {
    /// Turns lines into sound when they are connected and back into decoration when
    /// the last cable is gone. Safe to repeat; only lines are touched.
    pub fn update_lines(&mut self) {
        if !self.elements.iter().any(Element::is_line) {
            return;
        }
        let wanted: Vec<(Id, Role)> = self
            .elements
            .iter()
            .filter(|e| e.is_line())
            .map(|e| (e.id, self.wanted_role(e)))
            .collect();
        for (id, role) in wanted {
            let e = self.element_mut(id).unwrap();
            if e.role() != role {
                e.become_role(role);
            }
        }
    }
    fn wanted_role(&self, line: &Element) -> Role {
        let connected = self.elements.iter().any(|e| {
            let Drawing::Arrow { from, to } = &e.drawing else {
                return false;
            };
            let other = match (from.attached, to.attached) {
                (Some(a), Some(b)) if a == line.id && b != line.id => Some((b, false)),
                (Some(a), Some(b)) if b == line.id && a != line.id => Some((a, true)),
                _ => None,
            };
            other.is_some_and(|(id, incoming)| {
                self.element(id).is_some_and(|e| match &e.drawing {
                    Drawing::Rectangle { .. } => e.module().is_some(),
                    Drawing::Text { .. } => incoming,
                    _ => e.is_line(),
                })
            })
        });
        match (&line.drawing, connected) {
            (Drawing::Line { .. }, true) => Role::Fader,
            _ => Role::Decoration,
        }
    }
}

impl Element {
    fn become_role(&mut self, role: Role) {
        let line = self.line.get_or_insert_with(Default::default);
        line.role = role;
        let settings = line.text.split_once('\n').map(|(_, rest)| rest.to_owned());
        line.text = role.code().into();
        if let Some(settings) = settings {
            line.text.push('\n');
            line.text.push_str(&settings);
        }
        if role == Role::Decoration {
            // Settings stay for the next time; without any, no trace is left.
            if !line.text.contains('\n') {
                self.line = None;
                self.exposed = None;
            }
        } else if self.exposed.is_none() {
            self.exposed = Some(role.exposed());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        audio::Engine,
        graph::Graph,
        model::{Endpoint, INK},
        parser::Output,
        project,
    };

    pub(crate) fn boxed(p: &mut Project, text: &str) -> Id {
        p.add(
            Drawing::Rectangle {
                position: [0.0; 2],
                size: [100.0; 2],
                text: text.into(),
            },
            INK,
        )
    }
    pub(crate) fn cable(p: &mut Project, a: Id, b: Id, parameter: Option<Param>) -> Id {
        let end = |id, parameter| Endpoint {
            position: [0.0; 2],
            attached: Some(id),
            output: Output::Main,
            parameter,
        };
        let id = p.add(
            Drawing::Arrow {
                from: end(a, None),
                to: end(b, parameter),
            },
            INK,
        );
        crate::graph::interpret_new_connection(p, id);
        id
    }

    #[test]
    fn a_straight_line_is_a_fader_only_while_connected() {
        let mut p = Project::empty();
        let line = p.add(
            Drawing::Line {
                from: [0.0, 0.0],
                to: [0.0, 200.0],
            },
            INK,
        );
        let original = p.clone();
        p.update_lines();
        assert_eq!(p, original, "an old sketch is left as it is");
        let gain = boxed(&mut p, "GAIN");
        let note = boxed(&mut p, "just a note");
        // An arrow to a decorative box is still only a drawing.
        let arrow = cable(&mut p, line, note, None);
        p.update_lines();
        assert_eq!(p.element(line).unwrap().role(), Role::Decoration);
        p.elements.retain(|e| e.id != arrow);

        let wire = cable(&mut p, line, gain, Some(Param::Amplitude));
        assert_eq!(p.element(line).unwrap().role(), Role::Fader);
        let graph = Graph::from_project(&p);
        assert!(graph.warnings.is_empty(), "{:?}", graph.warnings);
        assert_eq!(graph.edges.len(), 1);
        // Upwards is more, however the line was drawn.
        assert_eq!(
            p.element(line).unwrap().fader_ends(),
            Some(([0.0, 200.0], [0.0, 0.0]))
        );
        Param::Value.write(p.element_mut(line).unwrap().text_mut().unwrap(), 0.75);
        let loaded = project::decode(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(loaded, p, "the position is saved");
        let mut engine = Engine::new(&Graph::from_project(&loaded), 48_000.0);
        engine.sample(true, false);
        assert_eq!(engine.value(line), Some(0.75));

        p.elements.retain(|e| e.id != wire);
        p.update_lines();
        assert_eq!(p.element(line).unwrap().role(), Role::Decoration);
        assert!(p.element(line).unwrap().module().is_none());
        cable(&mut p, line, gain, None);
        assert_eq!(p.element(line).unwrap().module().unwrap().value, 0.75);
    }

    #[test]
    fn moving_a_fader_is_smooth() {
        let mut p = Project::empty();
        let line = p.add(
            Drawing::Line {
                from: [0.0, 0.0],
                to: [100.0, 10.0],
            },
            INK,
        );
        let gain = boxed(&mut p, "GAIN");
        cable(&mut p, line, gain, None);
        let mut set = |value: f32| {
            Param::Value.write(p.element_mut(line).unwrap().text_mut().unwrap(), value);
            Graph::from_project(&p)
        };
        let mut engine = Engine::new(&set(0.0), 48_000.0);
        engine.sample(true, false);
        let mut next = Engine::new(&set(1.0), 48_000.0);
        next.inherit(&mut engine);
        let mut last = 0.0;
        for _ in 0..4800 {
            next.sample(true, false);
            let value = next.value(line).unwrap();
            assert!((value - last).abs() < 0.0015, "step {}", value - last);
            last = value;
        }
        assert!(last > 0.99);
    }
}

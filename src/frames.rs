//! Frames: boxes around other boxes. A frame only changes how its contents are shown and
//! handled; the sound graph never sees it, so collapsing one can't change the sound.
use crate::{
    model::{Drawing, Element, Id, Point, Project, INK},
    parser::{Output, Param},
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    /// Everything inside, also inside frames inside. Cables between them are not listed.
    #[serde(default)]
    pub members: Vec<Id>,
    /// Its size when open; only while it is collapsed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_size: Option<Point>,
    /// Ports that were ever used; they stay when their cable goes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ports: Vec<Port>,
    /// More than one: played as that many copies by a KEYBOARD or PIANO ROLL.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub voices: u8,
}
fn is_zero(n: &u8) -> bool {
    *n == 0
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Body,
    Parameter(Param),
    Output(Output),
}
/// A point of a box inside that can be reached from outside.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Port {
    pub id: Id,
    pub side: Side,
}
impl Port {
    pub fn is_output(&self) -> bool {
        matches!(self.side, Side::Output(_))
    }
}

pub const HEADER: f32 = 44.0;
const ROW: f32 = 28.0;
const WIDTH: f32 = 230.0;
const MARGIN: f32 = 40.0;

impl Element {
    pub fn is_collapsed(&self) -> bool {
        self.group.as_ref().is_some_and(|g| g.open_size.is_some())
    }
    fn area(&self) -> Option<(Point, Point)> {
        match &self.drawing {
            Drawing::Rectangle { position, size, .. } => {
                let size = match &self.group {
                    Some(g) => g.open_size.unwrap_or(*size),
                    None => *size,
                };
                Some((*position, [position[0] + size[0], position[1] + size[1]]))
            }
            Drawing::Text { position, .. } => Some((*position, *position)),
            Drawing::Line { from, to } => Some(around([*from, *to].iter())),
            Drawing::Freehand { points } if !points.is_empty() => Some(around(points.iter())),
            Drawing::Freehand { .. } => None,
            // Cables follow what they join; a loose arrow is a drawing like any other.
            Drawing::Arrow { from, to } => (from.attached.is_none() && to.attached.is_none())
                .then(|| around([from.position, to.position].iter())),
        }
    }
}
fn around<'a>(points: impl Iterator<Item = &'a Point>) -> (Point, Point) {
    points.fold(
        ([f32::MAX; 2], [f32::MIN; 2]),
        |(low, high): (Point, Point), p| {
            (
                [low[0].min(p[0]), low[1].min(p[1])],
                [high[0].max(p[0]), high[1].max(p[1])],
            )
        },
    )
}

impl Project {
    /// What a frame holds follows from where things lie, as long as it is open.
    pub fn update_frames(&mut self) {
        if self.elements.iter().all(|e| e.group.is_none()) {
            return;
        }
        let hidden = self.hidden();
        let known: HashSet<Id> = self.elements.iter().map(|e| e.id).collect();
        let found: Vec<(Id, Vec<Id>)> = self
            .elements
            .iter()
            .filter(|f| f.group.is_some())
            .map(|f| {
                let group = f.group.as_ref().unwrap();
                let mut members = group.members.clone();
                if f.is_collapsed() || hidden.contains(&f.id) {
                    members.retain(|id| known.contains(id));
                } else {
                    let (low, high) = f.area().unwrap();
                    let inside = |e: &&Element| {
                        e.id != f.id
                            && !hidden.contains(&e.id)
                            && self.shown_area(e).is_some_and(|(a, b)| {
                                a[0] >= low[0]
                                    && a[1] >= low[1]
                                    && b[0] <= high[0]
                                    && b[1] <= high[1]
                                    // Two frames of the same area hold neither the other.
                                    && (a, b) != (low, high)
                            })
                    };
                    members = self.elements.iter().filter(inside).map(|e| e.id).collect();
                    // Along with a collapsed frame comes what it hides.
                    for e in self.elements.iter().filter(inside) {
                        if e.is_collapsed() {
                            members.extend(&e.group.as_ref().unwrap().members);
                        }
                    }
                    members.retain(|id| known.contains(id));
                    members.sort_unstable();
                    members.dedup();
                }
                (f.id, members)
            })
            .collect();
        for (id, members) in found {
            let group = self.element_mut(id).unwrap().group.as_mut().unwrap();
            group.ports.retain(|p| members.contains(&p.id));
            group.members = members.into_iter().filter(|m| *m != id).collect();
        }
    }
    /// The area something takes up now, so a collapsed frame counts as its small box.
    fn shown_area(&self, e: &Element) -> Option<(Point, Point)> {
        match &e.drawing {
            Drawing::Rectangle { position, size, .. } => {
                Some((*position, [position[0] + size[0], position[1] + size[1]]))
            }
            _ => e.area(),
        }
    }
    /// Everything that can't be seen because a frame around it is collapsed.
    pub fn hidden(&self) -> HashSet<Id> {
        let mut hidden: HashSet<Id> = HashSet::new();
        for e in &self.elements {
            if e.is_collapsed() {
                let members = &e.group.as_ref().unwrap().members;
                hidden.extend(members.iter().filter(|id| **id != e.id));
            }
        }
        if hidden.is_empty() {
            return hidden;
        }
        let cables: Vec<Id> = self
            .elements
            .iter()
            .filter(|e| match &e.drawing {
                Drawing::Arrow { from, to } => match (from.attached, to.attached) {
                    (Some(a), Some(b)) => {
                        self.hidden_by(a).is_some() && self.hidden_by(a) == self.hidden_by(b)
                    }
                    (Some(a), None) | (None, Some(a)) => hidden.contains(&a),
                    (None, None) => false,
                },
                _ => false,
            })
            .map(|e| e.id)
            .collect();
        hidden.extend(cables);
        hidden
    }
    /// The outermost collapsed frame around something.
    pub fn hidden_by(&self, id: Id) -> Option<Id> {
        let around = |id: Id| {
            self.elements.iter().filter(move |e| {
                e.is_collapsed() && e.id != id && e.group.as_ref().unwrap().members.contains(&id)
            })
        };
        around(id)
            .find(|f| around(f.id).next().is_none())
            .map(|f| f.id)
    }
    /// Adds what is inside selected frames.
    pub fn with_contents(&self, ids: &HashSet<Id>) -> HashSet<Id> {
        let mut all = ids.clone();
        for e in self.elements.iter().filter(|e| ids.contains(&e.id)) {
            if let Some(group) = &e.group {
                all.extend(&group.members);
            }
        }
        all
    }
    /// Draws a frame around these, behind everything else.
    pub fn add_frame(&mut self, position: Point, size: Point, name: &str) -> Id {
        let id = self.add(
            Drawing::Rectangle {
                position,
                size,
                text: name.into(),
            },
            INK,
        );
        let mut e = self.elements.pop().unwrap();
        e.group = Some(Frame::default());
        self.elements.insert(0, e);
        self.update_frames();
        id
    }
    pub fn frame_around(&mut self, ids: &HashSet<Id>, name: &str) -> Option<Id> {
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        let hidden = self.hidden();
        for e in self.elements.iter().filter(|e| ids.contains(&e.id)) {
            if hidden.contains(&e.id) {
                continue;
            }
            let Some((mut a, b)) = self.shown_area(e) else {
                continue;
            };
            // Parameters stand above their box.
            if let Some(m) = e.module() {
                let rows = e.visible_parameters(m.kind).len();
                if rows > 0 {
                    a[1] -= rows as f32 * 25.0 + crate::model::PARAMETER_GAP;
                }
            }
            for axis in 0..2 {
                low[axis] = low[axis].min(a[axis]);
                high[axis] = high[axis].max(b[axis]);
            }
        }
        if low[0] > high[0] {
            return None;
        }
        let position = [low[0] - MARGIN, low[1] - MARGIN - 10.0];
        let size = [
            high[0] - low[0] + 2.0 * MARGIN,
            high[1] - low[1] + 2.0 * MARGIN + 10.0,
        ];
        Some(self.add_frame(position, size, name))
    }
    /// Every way in and out: kept ports first, then cables that cross the frame.
    pub fn ports(&self, frame: Id) -> Vec<Port> {
        let Some(group) = self.element(frame).and_then(|e| e.group.as_ref()) else {
            return vec![];
        };
        let exists = |id: Option<Id>| id.is_some_and(|id| self.element(id).is_some());
        let mut ports = group.ports.clone();
        for e in &self.elements {
            let Drawing::Arrow { from, to } = &e.drawing else {
                continue;
            };
            let within = |id: Option<Id>| id.filter(|id| group.members.contains(id));
            let port = match (within(from.attached), within(to.attached)) {
                (Some(id), None) if exists(to.attached) => Port {
                    id,
                    side: Side::Output(from.output),
                },
                (None, Some(id)) if exists(from.attached) => Port {
                    id,
                    side: to.parameter.map_or(Side::Body, Side::Parameter),
                },
                _ => continue,
            };
            if !ports.contains(&port) {
                ports.push(port);
            }
        }
        ports
    }
    /// Closes an open frame into a box with ports, or opens it again.
    pub fn toggle_frame(&mut self, frame: Id) {
        if self.element(frame).is_none_or(|e| e.group.is_none()) {
            return;
        }
        self.update_frames();
        let ports = self.ports(frame);
        let inputs = ports.iter().filter(|p| !p.is_output()).count();
        let rows = inputs.max(ports.len() - inputs).max(1);
        let e = self.element_mut(frame).unwrap();
        let Drawing::Rectangle { size, .. } = &mut e.drawing else {
            return;
        };
        let group = e.group.as_mut().unwrap();
        group.ports = ports;
        if let Some(open) = group.open_size.take() {
            *size = open;
        } else {
            group.open_size = Some(*size);
            *size = [WIDTH, HEADER + rows as f32 * ROW + 12.0];
        }
    }
    /// Where a port sits on the outermost collapsed frame that hides its box.
    pub fn port_position(&self, id: Id, side: Side) -> Option<Point> {
        let frame = self.hidden_by(id)?;
        let Drawing::Rectangle { position, size, .. } = &self.element(frame)?.drawing else {
            return None;
        };
        let port = Port { id, side };
        let ports = self.ports(frame);
        let same: Vec<_> = ports
            .iter()
            .filter(|p| p.is_output() == port.is_output())
            .collect();
        let index = same.iter().position(|p| **p == port)?;
        let row = ((size[1] - HEADER - 12.0) / same.len() as f32).min(ROW);
        Some([
            position[0] + if port.is_output() { size[0] } else { 0.0 },
            position[1] + HEADER + (index as f32 + 0.5) * row,
        ])
    }
    /// The parameter's value box on a collapsed frame.
    pub(crate) fn port_chip(&self, id: Id, parameter: Param) -> Option<(Point, Point)> {
        let at = self.port_position(id, Side::Parameter(parameter))?;
        Some(([at[0] + 8.0, at[1] - 10.0], [118.0, 20.0]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{audio::Engine, graph::Graph, project};

    /// CLOCK → [KICK → GAIN] → OUT, and LFO → KICK Decay.
    fn patch() -> (Project, Id) {
        use crate::recipes::{assemble, audio, control};
        let mut p = assemble(
            &[
                ("CLOCK\nBPM 240", 0.0, 0.0),
                ("KICK", 2.0, 0.0),
                ("GAIN", 3.0, 0.0),
                ("OUT", 5.0, 0.0),
                ("LFO\n3 Hz", 0.0, 2.0),
            ],
            &[
                audio(0, 1),
                audio(1, 2),
                audio(2, 3),
                control(4, 1, Param::Decay, 0.2),
            ],
        );
        let frame = p.frame_around(&[2, 3].into(), "MY KICK").unwrap();
        (p, frame)
    }
    fn group(p: &Project, id: Id) -> &Frame {
        p.element(id).unwrap().group.as_ref().unwrap()
    }
    fn sound(p: &Project) -> Vec<[f32; 2]> {
        let mut e = Engine::new(&Graph::from_project(p), 48_000.0);
        (0..48_000).map(|_| e.sample_stereo(true, false)).collect()
    }

    #[test]
    fn a_frame_holds_what_lies_in_it_and_is_no_module() {
        let (mut p, frame) = patch();
        assert_eq!(group(&p, frame).members, [2, 3]);
        let kick = p.add_frame([900.0, 900.0], [50.0, 50.0], "KICK");
        assert!(p.element(kick).unwrap().module().is_none());
        assert!(group(&p, kick).members.is_empty());
        // Out it goes.
        p.element_mut(3).unwrap().translate([3000.0, 0.0]);
        p.update_frames();
        assert_eq!(group(&p, frame).members, [2]);
        assert_eq!(p.with_contents(&[frame].into()), [frame, 2].into());
    }

    #[test]
    fn crossing_cables_become_ports_and_the_sound_stays() {
        let (mut p, frame) = patch();
        let graph = Graph::from_project(&p);
        let before = sound(&p);
        assert!(before.iter().any(|x| x[0].abs() > 0.01));
        let original = p.clone();
        p.toggle_frame(frame);
        assert!(p.element(frame).unwrap().is_collapsed());
        assert_eq!(
            p.ports(frame),
            [
                Port {
                    id: 2,
                    side: Side::Body
                },
                Port {
                    id: 3,
                    side: Side::Output(Output::Main)
                },
                Port {
                    id: 2,
                    side: Side::Parameter(Param::Decay)
                },
            ]
        );
        assert!(Graph::from_project(&p) == graph);
        assert_eq!(sound(&p), before);
        // The boxes and the cable between them are gone from view, the crossing ones not.
        assert_eq!(p.hidden(), [2, 3, 7].into());
        // Cables end on the box.
        let Drawing::Rectangle { position, size, .. } = p.element(frame).unwrap().drawing else {
            panic!()
        };
        for e in &p.elements {
            if let Drawing::Arrow { from, to } = &e.drawing {
                if p.hidden().contains(&e.id) {
                    continue;
                }
                let (a, b) = p.arrow_points(from, to);
                let at = if from.attached == Some(3) { a } else { b };
                assert!(at[0] >= position[0] && at[0] <= position[0] + size[0]);
                assert!(at[1] >= position[1] && at[1] <= position[1] + size[1]);
            }
        }
        // Saving and loading keep it all.
        let loaded = project::decode(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(loaded, p);
        assert_eq!(sound(&loaded), before);
        p.toggle_frame(frame);
        assert_eq!(sound(&p), before);
        // Ports are remembered; everything else is as it was.
        p.element_mut(frame)
            .unwrap()
            .group
            .as_mut()
            .unwrap()
            .ports
            .clear();
        assert_eq!(p, original);
    }

    #[test]
    fn a_port_stays_when_its_cable_goes_and_takes_a_new_one() {
        let (mut p, frame) = patch();
        p.toggle_frame(frame);
        p.elements.retain(|e| {
            !matches!(&e.drawing, Drawing::Arrow { to, .. } if to.parameter == Some(Param::Decay))
        });
        assert_eq!(p.ports(frame).len(), 3);
        let bounds = p.parameter_bounds(2, Param::Decay).unwrap();
        assert!(p.parameter_bounds(2, Param::Drive).is_none());
        assert!(p.output_position(3, Output::Main).is_some());
        assert!(p.output_position(2, Output::Main).is_none());
        p.element_mut(frame).unwrap().translate([100.0, 50.0]);
        let moved = p.parameter_bounds(2, Param::Decay).unwrap();
        assert_eq!(moved.0, [bounds.0[0] + 100.0, bounds.0[1] + 50.0]);
        // A box that is deleted takes its ports along.
        p.elements.retain(|e| e.id != 2);
        p.update_frames();
        assert_eq!(p.ports(frame).len(), 1);
    }

    #[test]
    fn frames_nest() {
        let (mut p, inner) = patch();
        let before = sound(&p);
        p.toggle_frame(inner);
        let outer = p.frame_around(&[1, inner].into(), "OUTER").unwrap();
        let mut members = group(&p, outer).members.clone();
        members.sort_unstable();
        assert_eq!(members, [1, 2, 3, inner]);
        assert_eq!(p.hidden_by(2), Some(inner));
        p.toggle_frame(outer);
        assert_eq!(p.hidden_by(2), Some(outer));
        assert_eq!(p.hidden_by(inner), Some(outer));
        assert!(p.port_position(3, Side::Output(Output::Main)).is_some());
        assert_eq!(sound(&p), before);
        p.update_frames();
        assert_eq!(group(&p, outer).members, members);
        p.toggle_frame(outer);
        p.toggle_frame(inner);
        assert_eq!(p.hidden(), HashSet::new());
        assert_eq!(sound(&p), before);
        assert_eq!(group(&p, inner).members, [2, 3]);
    }

    #[test]
    fn a_copy_is_a_frame_of_its_own() {
        let (mut p, frame) = patch();
        p.toggle_frame(frame);
        let ids = p.with_contents(&[frame].into());
        let mut clip = Project::empty();
        clip.elements = p
            .elements
            .iter()
            .filter(|e| ids.contains(&e.id) || e.id == 7)
            .cloned()
            .collect();
        clip.next_id = p.next_id;
        let new = p.merge(clip, [500.0, 0.0]);
        let copy = *new
            .iter()
            .find(|id| p.element(**id).unwrap().group.is_some())
            .unwrap();
        let group = group(&p, copy);
        assert_eq!(group.members.len(), 2);
        assert!(group.members.iter().all(|id| new.contains(id)));
        assert!(group.ports.iter().all(|port| new.contains(&port.id)));
        assert_eq!(group.ports.len(), 3);
        p.update_frames();
        assert_eq!(p.ports(copy).len(), 3);
    }

    #[test]
    fn broken_frames_are_harmless() {
        let (mut p, frame) = patch();
        p.toggle_frame(frame);
        let group = p.element_mut(frame).unwrap().group.as_mut().unwrap();
        // Itself, and what isn't there.
        group.members.extend([frame, 999]);
        group.ports.push(Port {
            id: 999,
            side: Side::Body,
        });
        let mut p = project::decode(&serde_json::to_string(&p).unwrap()).unwrap();
        p.hidden();
        p.update_frames();
        assert_eq!(p.ports(frame).len(), 3);
        let bad = serde_json::to_string(&p)
            .unwrap()
            .replace("\"open_size\":[", "\"open_size\":[-5,");
        assert!(project::decode(&bad).is_err());
    }
}

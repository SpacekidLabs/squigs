//! Drawn lines that carry sound. A line is decoration until a cable joins it to a
//! module; what it becomes is stored with it, so a saved sketch needs no rules to play.
use crate::{
    model::{Drawing, Element, Id, Point, Project},
    parser::{Kind, Output, Param},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    #[default]
    Decoration,
    /// A straight line: a dot on it sets a value.
    Fader,
    /// Only outputs: one cycle of a waveform.
    Wave,
    /// A cable into Trigger: one pass from left to right.
    Motion,
    /// Sound in and out: what happens to it. A filter unless chosen otherwise.
    Filter,
    Distortion,
    Spectrum,
    /// Chosen only: the level of each partial of a sound, from left to right.
    Partials,
}
impl Role {
    /// The module name its settings start with.
    pub fn code(self) -> &'static str {
        match self {
            Self::Decoration => "",
            Self::Fader => "FADER",
            Self::Wave => "LINE WAVE",
            Self::Motion => "LINE MOTION",
            Self::Filter => "LINE FILTER",
            Self::Distortion => "LINE SHAPE",
            Self::Spectrum => "LINE SPECTRUM",
            Self::Partials => "LINE PARTIALS",
        }
    }
    /// What the canvas calls it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Decoration => "decoration",
            Self::Fader => "fader",
            Self::Wave => "waveform",
            Self::Motion => "motion",
            Self::Filter => "filter",
            Self::Distortion => "distortion",
            Self::Spectrum => "spectrum",
            Self::Partials => "set of partials",
        }
    }
    fn exposed(self) -> Vec<Param> {
        match self {
            Self::Wave | Self::Partials => vec![Param::Frequency],
            Self::Motion => vec![Param::Trigger, Param::Time],
            _ => vec![],
        }
    }
    /// What a freehand line can be told to be.
    pub const CHOICES: [Self; 6] = [
        Self::Wave,
        Self::Partials,
        Self::Motion,
        Self::Filter,
        Self::Distortion,
        Self::Spectrum,
    ];
}

/// What a line is while connected, and its settings.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Line {
    #[serde(default)]
    pub role: Role,
    /// Overrides what the connections would make of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen: Option<Role>,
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
        // Where each cable from or to something that can carry a signal lands.
        let mut outgoing = false;
        let mut incoming = vec![];
        for e in &self.elements {
            let Drawing::Arrow { from, to } = &e.drawing else {
                continue;
            };
            let (Some(a), Some(b)) = (from.attached, to.attached) else {
                continue;
            };
            if a == b || (a != line.id && b != line.id) {
                continue;
            }
            let other = if a == line.id { b } else { a };
            let carries = self.element(other).is_some_and(|e| match &e.drawing {
                Drawing::Rectangle { .. } => e.module().is_some(),
                Drawing::Text { .. } => a == other,
                _ => e.is_line(),
            });
            if !carries {
                continue;
            }
            if a == line.id {
                outgoing = true;
            } else {
                incoming.push(to.parameter);
            }
        }
        if !outgoing && incoming.is_empty() {
            return Role::Decoration;
        }
        if matches!(line.drawing, Drawing::Line { .. }) {
            return Role::Fader;
        }
        if let Some(role) = line.line.as_ref().and_then(|l| l.chosen) {
            return role;
        }
        if incoming.contains(&Some(Param::Trigger)) {
            Role::Motion
        } else if incoming.contains(&None) {
            Role::Filter
        } else {
            Role::Wave
        }
    }
}

/// Where a new cable to the middle of a freehand line lands: pitches go to Frequency,
/// gates and triggers to Trigger, everything else is sound to be shaped.
pub fn landing(project: &Project, wire: Id) -> Option<Param> {
    let Drawing::Arrow { from, to } = &project.element(wire)?.drawing else {
        return None;
    };
    let target = project.element(to.attached?)?;
    if to.parameter.is_some() || !matches!(target.drawing, Drawing::Freehand { .. }) {
        return None;
    }
    let source = project.element(from.attached?)?.module()?;
    Some(match carries(&source, from.output) {
        Carries::Pitch => Param::Frequency,
        Carries::Event => Param::Trigger,
        Carries::Signal => return None,
    })
}

/// What a box's output is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Carries {
    Pitch,
    Event,
    Signal,
}
pub fn carries(source: &crate::parser::Module, output: Output) -> Carries {
    let notes = source.pattern.mode != crate::sequence::ValueMode::Raw;
    let main = output == Output::Main;
    let voice = output.voice().map(|(_, port)| port);
    let pitch = match source.kind {
        Kind::Keyboard | Kind::PianoRoll => main || voice == Some(0),
        Kind::Transpose => main,
        Kind::Steps => main && notes && !source.pattern.gate_grid,
        Kind::Curve | Kind::Quantizer => main && notes,
        _ => false,
    };
    let event = match source.kind {
        Kind::Clock
        | Kind::Divider
        | Kind::Multiplier
        | Kind::Swing
        | Kind::GateLength
        | Kind::Compare => output != Output::Phase,
        Kind::Steps if main => source.pattern.gate_grid,
        Kind::Steps if output as usize >= Output::Row2 as usize => true,
        _ => {
            matches!(output, Output::Gate | Output::Trigger | Output::End)
                || matches!(voice, Some(1 | 2))
        }
    };
    if pitch {
        Carries::Pitch
    } else if event {
        Carries::Event
    } else {
        Carries::Signal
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
            if !line.text.contains('\n') && line.chosen.is_none() {
                self.line = None;
                self.exposed = None;
            }
        } else {
            let shown = self.exposed.get_or_insert_with(Vec::new);
            for param in role.exposed() {
                if !shown.contains(&param) {
                    shown.push(param);
                }
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        audio::Engine,
        graph::Graph,
        model::{Endpoint, Mapping, INK},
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

    fn scribble(p: &mut Project) -> Id {
        let points = (0..=100)
            .map(|i| {
                let x = i as f32 / 100.0;
                [x * 300.0, (x * std::f32::consts::TAU).sin() * -60.0]
            })
            .collect();
        p.add(Drawing::Freehand { points }, INK)
    }

    #[test]
    fn connections_decide_what_a_freehand_line_is() {
        let mut p = Project::empty();
        let line = scribble(&mut p);
        let original = p.clone();
        p.update_lines();
        assert_eq!(p, original);
        let role = |p: &Project| p.element(line).unwrap().role();
        let out = boxed(&mut p, "OUT");
        let noise = boxed(&mut p, "NOISE");
        let clock = boxed(&mut p, "CLOCK\n4 Hz");
        let keys = boxed(&mut p, "KEYBOARD");
        let start = p.clone();

        // Only an output: a waveform; a pitch doesn't change that.
        cable(&mut p, line, out, None);
        assert_eq!(role(&p), Role::Wave);
        let pitch = cable(&mut p, keys, line, None);
        let Drawing::Arrow { to, .. } = &p.element(pitch).unwrap().drawing else {
            unreachable!()
        };
        assert_eq!(to.parameter, Some(Param::Frequency));
        assert_eq!(p.element(pitch).unwrap().mapping, Mapping::Replace);
        assert_eq!(role(&p), Role::Wave);
        assert!(Graph::from_project(&p).warnings.is_empty());

        // A clock lands on Trigger: motion.
        p = start.clone();
        cable(&mut p, line, out, None);
        let clocked = cable(&mut p, clock, line, None);
        assert_eq!(role(&p), Role::Motion);
        assert!(Graph::from_project(&p).warnings.is_empty());
        p.elements.retain(|e| e.id != clocked);
        p.update_lines();
        assert_eq!(role(&p), Role::Wave);

        // Sound in and out: a response, whichever cable came first.
        p = start.clone();
        cable(&mut p, noise, line, None);
        cable(&mut p, line, out, None);
        assert_eq!(role(&p), Role::Filter);
        assert!(Graph::from_project(&p).warnings.is_empty());
        let text = serde_json::to_string(&p).unwrap();
        assert_eq!(project::decode(&text).unwrap(), p);

        // The choice overrides the rules and survives disconnecting.
        p.element_mut(line).unwrap().line.as_mut().unwrap().chosen = Some(Role::Distortion);
        p.update_lines();
        assert_eq!(role(&p), Role::Distortion);
        p.elements
            .retain(|e| !matches!(e.drawing, Drawing::Arrow { .. }));
        p.update_lines();
        assert_eq!(role(&p), Role::Decoration);
        assert!(Graph::from_project(&p).nodes.iter().all(|n| n.id != line));
        cable(&mut p, line, out, None);
        assert_eq!(role(&p), Role::Distortion);
    }

    #[test]
    fn lines_can_feed_lines_and_leave_old_versions_of_the_sketch_alone() {
        let mut p = Project::empty();
        let wave = scribble(&mut p);
        let response = scribble(&mut p);
        let out = boxed(&mut p, "OUT");
        cable(&mut p, wave, response, None);
        cable(&mut p, response, out, None);
        assert_eq!(p.element(wave).unwrap().role(), Role::Wave);
        assert_eq!(p.element(response).unwrap().role(), Role::Filter);
        let mut engine = Engine::new(&Graph::from_project(&p), 48_000.0);
        let peak = (0..4800).fold(0.0f32, |peak, _| peak.max(engine.sample(true, false).abs()));
        assert!(peak > 0.1, "{peak}");
    }

    /// Plays a connected drawing on its own and returns its samples.
    fn play(points: Vec<Point>, hz: f32, samples: usize) -> Vec<f32> {
        let mut p = Project::empty();
        let line = p.add(Drawing::Freehand { points }, INK);
        let out = boxed(&mut p, "OUT");
        cable(&mut p, line, out, None);
        let text = p.element_mut(line).unwrap().text_mut().unwrap();
        Param::Frequency.write(text, hz);
        Param::Amplitude.write(text, 1.0);
        let mut engine = Engine::new(&Graph::from_project(&p), 48_000.0);
        (0..samples)
            .map(|_| {
                engine.sample(true, false);
                engine.value(line).unwrap()
            })
            .collect()
    }

    #[test]
    fn a_drawn_cycle_plays_its_shape_in_tune_without_a_seam() {
        // A lopsided hump, ends at different heights.
        let points: Vec<Point> = (0..=200)
            .map(|i| {
                let x = i as f32 / 200.0;
                [x * 300.0, -100.0 * (x * 3.0).sin() - 40.0 * x]
            })
            .collect();
        let out = play(points.clone(), 100.0, 48_000);
        // Shape: correlate one cycle with the drawing.
        let drawn = crate::drawn::Stroke::new(&points).unwrap().over_time(480);
        let cycle = &out[48_000 - 480..];
        let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
        let (a, b) = (mean(&drawn), mean(cycle));
        let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
        for (x, y) in drawn.iter().zip(cycle) {
            ab += (x - a) * (y - b);
            aa += (x - a) * (x - a);
            bb += (y - b) * (y - b);
        }
        let likeness = ab / (aa * bb).sqrt();
        assert!(likeness > 0.98, "{likeness}");
        // In tune: a second later the cycle is still in the same place. The steep seam
        // magnifies rounding: 0.06 there is less than a thousandth of a cycle.
        for i in 0..480 {
            assert!((out[i] - out[47_520 + i]).abs() < 0.06, "{i}");
        }
        // No click: the seam is no steeper than a drawn edge of 3% of the cycle.
        let step = out
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max);
        assert!(step < 0.25, "{step}");

        // High notes: a saw-like drawing has no audible aliasing.
        let saw = vec![[0.0, 100.0], [300.0, 0.0]];
        let bin = 1501;
        let out = play(saw, bin as f32 * 48_000.0 / 16_384.0, 48_000 + 16_384);
        let level = crate::wavetable::tests::unwanted(&out[48_000..], bin);
        assert!(level < -45.0, "{level} dB");
    }

    /// Falls from 1 to 0.36 and 0, so a restart jumps.
    fn motion(clock: Option<&str>, settings: &str) -> (Engine, Id) {
        let mut p = Project::empty();
        let line = p.add(
            Drawing::Freehand {
                points: vec![[0.0, 0.0], [150.0, 80.0], [300.0, 125.0]],
            },
            INK,
        );
        let gain = boxed(&mut p, "GAIN");
        cable(&mut p, line, gain, Some(Param::Amplitude));
        if let Some(clock) = clock {
            let clock = boxed(&mut p, clock);
            cable(&mut p, clock, line, None);
        }
        let drawn = p.element_mut(line).unwrap().line.as_mut().unwrap();
        drawn.chosen = Some(Role::Motion);
        drawn.text.push_str(settings);
        p.update_lines();
        let graph = Graph::from_project(&p);
        assert!(graph.warnings.is_empty(), "{:?}", graph.warnings);
        (Engine::new(&graph, 48_000.0), line)
    }

    #[test]
    fn a_motion_plays_once_per_trigger_for_the_length_that_was_set() {
        // Twice a second, 100 ms long.
        let (mut engine, line) = motion(Some("CLOCK\n2 Hz"), "\nTIME 100 ms");
        let out: Vec<f32> = (0..72_000)
            .map(|_| {
                engine.sample(true, false);
                engine.value(line).unwrap()
            })
            .collect();
        for start in [0, 24_000, 48_000] {
            assert!(out[start + 400] > 0.85, "starts at the top");
            assert!((out[start + 2400] - 0.36).abs() < 0.03, "halfway");
            assert!(out[start + 5000] < 0.02, "ends after 4800 samples");
            assert!(out[start + 20_000] < 0.02, "and stays there");
        }
        let (mut engine, line) = motion(Some("CLOCK\n0.1 Hz"), "\nTIME 4 s");
        for _ in 0..96_000 {
            engine.sample(true, false);
        }
        let halfway = engine.value(line).unwrap();
        assert!(
            (halfway - 0.36).abs() < 0.03,
            "longer than two seconds: {halfway}"
        );
    }

    #[test]
    fn a_motion_loops_and_neither_loops_nor_retriggers_click() {
        for (clock, settings) in [
            (None, "\nTIME 50 ms\nLOOP 1"),
            // Retriggered well before it ends.
            (Some("CLOCK\n30 Hz"), "\nTIME 60 ms"),
        ] {
            let (mut engine, line) = motion(clock, settings);
            let (mut last, mut largest, mut tops) = (0.0f32, 0.0f32, 0);
            for _ in 0..24_000 {
                engine.sample(true, false);
                let value = engine.value(line).unwrap();
                largest = largest.max((value - last).abs());
                if last < 0.6 && value >= 0.6 {
                    tops += 1;
                }
                last = value;
            }
            assert!(largest < 0.015, "{settings}: {largest}");
            assert!(tops >= 9, "{settings}: {tops}");
        }
    }

    #[test]
    fn drawn_responses_process_sound_and_restart_exactly() {
        for role in [Role::Filter, Role::Distortion, Role::Spectrum] {
            let mut p = Project::empty();
            let noise = boxed(&mut p, "NOISE\nAMP 0.5");
            let line = scribble(&mut p);
            let out = boxed(&mut p, "OUT");
            cable(&mut p, noise, line, None);
            cable(&mut p, line, out, None);
            p.element_mut(line).unwrap().line.as_mut().unwrap().chosen = Some(role);
            p.update_lines();
            let graph = Graph::from_project(&p);
            assert!(graph.warnings.is_empty(), "{:?}", graph.warnings);
            let mut engine = Engine::new(&graph, 48_000.0);
            let mut first = vec![];
            for _ in 0..8000 {
                engine.sample(true, false);
                first.push(engine.value(line).unwrap());
            }
            let power = first[4000..].iter().map(|x| x * x).sum::<f32>() / 4000.0;
            assert!(
                power > 1e-4 && first != vec![0.0; 8000],
                "{role:?}: {power}"
            );
            // Restart replays exactly.
            engine.restart();
            for (i, x) in first.iter().enumerate() {
                engine.sample(true, false);
                assert_eq!(engine.value(line), Some(*x), "{role:?} {i}");
            }
        }
    }

    /// A line whose height at each partial is `level`, told to be partials.
    fn partials(p: &mut Project, hz: f32, level: impl Fn(usize) -> f32) -> Id {
        let points = (0..crate::drawn::PARTIALS)
            .map(|i| [i as f32 * 8.0, -400.0 * level(i + 1)])
            .collect();
        let line = p.add(Drawing::Freehand { points }, INK);
        let out = boxed(p, "OUT");
        cable(p, line, out, None);
        let drawn = p.element_mut(line).unwrap().line.as_mut().unwrap();
        drawn.chosen = Some(Role::Partials);
        p.update_lines();
        let text = p.element_mut(line).unwrap().text_mut().unwrap();
        Param::Frequency.write(text, hz);
        Param::Amplitude.write(text, 1.0);
        line
    }
    fn spectrum_of(p: &Project, line: Id) -> Vec<f32> {
        const N: usize = 16_384;
        let mut engine = Engine::new(&Graph::from_project(p), 48_000.0);
        let mut data: Vec<_> = (0..4800 + N)
            .map(|_| {
                engine.sample(true, false);
                crate::fft::Complex::new(engine.value(line).unwrap(), 0.0)
            })
            .collect::<Vec<_>>()
            .split_off(4800);
        crate::fft::Fft::new(N).forward(&mut data);
        data[..N / 2].iter().map(|x| x.magnitude()).collect()
    }

    #[test]
    fn drawn_partials_have_their_drawn_levels() {
        // Two hills; partial 40 is the lowest, at nothing.
        let level = |n: usize| match n {
            1 => 1.0,
            40 => 0.0,
            _ => 0.1 + 0.8 * (n as f32 * 0.21).sin().powi(2),
        };
        let mut p = Project::empty();
        let bin = 100;
        let hz = bin as f32 * 48_000.0 / 16_384.0;
        let line = partials(&mut p, hz, level);
        let loaded = crate::project::decode(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(loaded, p);
        assert_eq!(loaded.element(line).unwrap().role(), Role::Partials);
        let found = spectrum_of(&loaded, line);
        for n in 1..=crate::drawn::PARTIALS {
            let ratio = found[n * bin] / found[bin];
            assert!(
                (ratio - level(n)).abs() < 0.005,
                "{n}: {ratio} for {}",
                level(n)
            );
        }
    }

    #[test]
    fn partials_above_half_the_rate_are_left_out() {
        for bin in [700usize, 1601, 3001, 6007] {
            let mut p = Project::empty();
            let hz = bin as f32 * 48_000.0 / 16_384.0;
            // Every partial at full level but the last.
            let line = partials(&mut p, hz, |n| (n < 64) as u8 as f32);
            let found = spectrum_of(&p, line);
            let top = found.iter().fold(0.0f32, |m, x| m.max(*x));
            for (k, x) in found.iter().enumerate() {
                if k % bin != 0 || k == 0 {
                    assert!(*x < top * 1.0e-3, "{hz} Hz: bin {k} at {}", x / top);
                }
            }
            assert!(found[bin] > top * 0.5);
        }
    }

    #[test]
    fn redrawing_partials_does_not_click() {
        let mut p = Project::empty();
        let line = partials(&mut p, 80.0, |n| (n == 1) as u8 as f32);
        let mut engine = Engine::new(&Graph::from_project(&p), 48_000.0);
        let mut last = 0.0f32;
        for round in 0..6 {
            let height = [1usize, 2, 3][round % 3];
            let points = (0..crate::drawn::PARTIALS)
                .map(|i| [i as f32 * 8.0, -400.0 * (i + 1 == height) as u8 as f32])
                .collect();
            p.element_mut(line).unwrap().drawing = Drawing::Freehand { points };
            let mut next = Engine::new(&Graph::from_project(&p), 48_000.0);
            next.inherit(&mut engine);
            engine = next;
            for _ in 0..5003 {
                engine.sample(true, false);
                let x = engine.value(line).unwrap();
                // The steepest of these partials, or two of them while they pass over.
                let limit = std::f32::consts::TAU * 80.0 * 5.0 / 48_000.0;
                assert!((x - last).abs() < limit, "{}", (x - last).abs());
                last = x;
            }
        }
    }
}

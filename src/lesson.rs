//! The first sketch: it asks for one thing at a time and sees when it is done. Only the
//! drawing decides, so it doesn't matter how, or whether more than that was drawn.
use crate::{
    graph::Graph,
    model::{Drawing, Project, INK, PARAMETER},
    parser::{Kind, Param},
};

/// What to do, and what that was good for.
pub const STEPS: [&str; 7] = [
    "Press P and draw a line in the empty space: any shape, wide rather than tall.",
    "Press A and drag from your line to the OUT box. The line is one wave now; OUT is the speakers.",
    "Press Space to hear it.",
    "Press L and draw a straight line below. Then press A and drag from it to the blue Frequency box of your first line.",
    "Press V and drag the dot on the straight line. It is a fader.",
    "Press R and drag a box in between. Type REVERB and press Enter. A box is what its first word says.",
    "Press A: drag from your line to the REVERB, and from there to OUT.",
];
pub const DONE: &str = "That is all there is to it: draw, name, connect. Modules lists the words a box knows, Library has finished sketches, F1 explains. Double-click anything for its settings.";

/// An OUT box and room to draw.
pub fn sketch() -> Project {
    let mut p = Project::empty();
    p.title = "Draw a sound".into();
    p.note("Draw a sound", [0.0, -120.0], 44.0, INK);
    p.note("Follow the card below.", [4.0, -55.0], 22.0, PARAMETER);
    let out = p.add(
        Drawing::Rectangle {
            position: [900.0, 100.0],
            size: [150.0, 90.0],
            text: "OUT\nGAIN 0.5".into(),
        },
        INK,
    );
    let e = p.element_mut(out).unwrap();
    e.compact = true;
    e.exposed = Some(vec![]);
    p
}

fn done(step: usize, p: &Project, g: &Graph, playing: bool) -> bool {
    let drawn = |id, straight: bool| {
        p.element(id).is_some_and(|e| match e.drawing {
            Drawing::Freehand { .. } => !straight,
            Drawing::Line { .. } => straight,
            _ => false,
        })
    };
    let kind = |i: usize| g.nodes[i].module.kind;
    let mut edges = g.edges.iter();
    match step {
        0 => p.elements.iter().any(|e| drawn(e.id, false)),
        1 => edges.any(|e| drawn(g.nodes[e.from].id, false) && kind(e.to) == Kind::Out),
        2 => playing,
        3 => {
            edges.any(|e| drawn(g.nodes[e.from].id, true) && e.parameter == Some(Param::Frequency))
        }
        4 => p.elements.iter().any(|e| {
            drawn(e.id, true) && e.line.as_ref().is_some_and(|l| l.text.contains("VALUE"))
        }),
        5 => g.nodes.iter().any(|n| {
            n.module.kind != Kind::Out
                && p.element(n.id)
                    .is_some_and(|e| matches!(e.drawing, Drawing::Rectangle { .. }))
        }),
        6 => g.edges.iter().any(|into| {
            let boxed = p
                .element(g.nodes[into.to].id)
                .is_some_and(|e| matches!(e.drawing, Drawing::Rectangle { .. }));
            boxed
                && drawn(g.nodes[into.from].id, false)
                && g.edges
                    .iter()
                    .any(|on| on.from == into.to && kind(on.to) == Kind::Out)
        }),
        _ => false,
    }
}
/// The step that comes next. Steps that are behind stay behind.
pub fn follow(mut step: usize, p: &Project, g: &Graph, playing: bool) -> usize {
    while step < STEPS.len() && done(step, p, g, playing) {
        step += 1;
    }
    step
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{audio::Engine, lines::tests::cable, project};

    fn next(step: usize, p: &mut Project, playing: bool) -> usize {
        p.update_lines();
        follow(step, p, &Graph::from_project(p), playing)
    }
    #[test]
    fn every_step_waits_for_what_it_asks_for() {
        let mut p = sketch();
        let out = p.elements.last().unwrap().id;
        let saved = serde_json::to_string(&p).unwrap();
        assert_eq!(project::decode(&saved).unwrap(), p);
        assert_eq!(next(0, &mut p, true), 0);
        let points = (0..50)
            .map(|i| [100.0 + 4.0 * i as f32, 100.0 + (i * i % 60) as f32])
            .collect();
        let line = p.add(Drawing::Freehand { points }, INK);
        assert_eq!(next(0, &mut p, false), 1);
        cable(&mut p, line, out, None);
        assert_eq!(next(1, &mut p, false), 2);
        // This is the moment it sounds.
        let mut engine = Engine::new(&Graph::from_project(&p), 48_000.0);
        let loud = (0..4800).map(|_| engine.sample(true, false).abs());
        let loud = loud.fold(0.0, f32::max);
        assert!((0.05..0.9).contains(&loud), "{loud}");
        assert_eq!(next(2, &mut p, true), 3);
        assert_eq!(next(3, &mut p, false), 3, "stopping doesn't go back");
        let from = [100.0, 300.0];
        let fader = p.add(
            Drawing::Line {
                from,
                to: [300.0, 300.0],
            },
            INK,
        );
        assert_eq!(next(3, &mut p, true), 3);
        cable(&mut p, fader, line, Some(Param::Frequency));
        assert_eq!(next(3, &mut p, true), 4);
        let text = &mut p.element_mut(fader).unwrap().line.as_mut().unwrap().text;
        *text = "FADER\nVALUE 0.7".into();
        assert_eq!(next(4, &mut p, true), 5);
        let boxed = crate::lines::tests::boxed(&mut p, "REVERB");
        assert_eq!(next(5, &mut p, true), 6);
        cable(&mut p, line, boxed, None);
        assert_eq!(next(6, &mut p, true), 6);
        cable(&mut p, boxed, out, None);
        assert_eq!(next(6, &mut p, true), STEPS.len());
        assert_eq!(next(0, &mut p, true), STEPS.len());
        assert!(Graph::from_project(&p).warnings.is_empty());
    }
}

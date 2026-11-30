//! Measurements, not checks. Run with
//! `cargo test --release --test measure -- --ignored --nocapture`.
use squigs::{
    audio::Engine,
    graph::Graph,
    model::{Drawing, Project, INK},
};
use std::time::Instant;

fn nanos_per_sample(graph: &Graph, metering: bool) -> f64 {
    let mut engine = Engine::new(graph, 48_000.0);
    engine.metering = metering;
    engine.watching = metering;
    (0..7)
        .map(|_| {
            let start = Instant::now();
            for _ in 0..48_000 {
                std::hint::black_box(engine.sample_stereo(true, true));
            }
            start.elapsed().as_nanos() as f64 / 48_000.0
        })
        .fold(f64::INFINITY, f64::min)
}

#[test]
#[ignore]
fn metering_overhead() {
    for (name, project) in [
        ("starter", Project::default()),
        ("planning", Project::planning_board()),
        ("sequencing", Project::sequencing_board()),
        ("instruments", Project::instrument_board()),
    ] {
        let graph = Graph::from_project(&project);
        let off = nanos_per_sample(&graph, false);
        let on = nanos_per_sample(&graph, true);
        println!(
            "{name}: {} boxes, {off:.0} ns/sample ({:.2}% at 48 kHz), metered {on:.0} ns",
            graph.nodes.len(),
            off * 48e-4
        );
    }
}

/// Cost of one box on its own, above an empty graph.
#[test]
#[ignore]
fn cost_per_module() {
    let cost = |labels: &[&str]| {
        let mut project = Project::empty();
        for label in labels {
            project.add(
                Drawing::Rectangle {
                    position: [0.0; 2],
                    size: [100.0; 2],
                    text: (*label).into(),
                },
                INK,
            );
        }
        nanos_per_sample(&Graph::from_project(&project), false)
    };
    let empty = cost(&[]);
    for role in squigs::lines::Role::CHOICES {
        let mut project = Project::empty();
        for _ in 0..10 {
            let line = project.add(
                Drawing::Freehand {
                    points: vec![[0.0, 50.0], [80.0, 0.0], [200.0, 90.0]],
                },
                INK,
            );
            project.element_mut(line).unwrap().line = Some(squigs::lines::Line {
                role,
                chosen: None,
                text: role.code().into(),
            });
        }
        let nanos = (nanos_per_sample(&Graph::from_project(&project), false) - empty) / 10.0;
        println!(
            "{:12} {nanos:6.1} ns/sample  {:.3}%",
            role.code(),
            nanos * 48e-4
        );
    }
    for entry in squigs::catalog::MODULES {
        // Ten copies, so the cost stands out from timer noise.
        let nanos = (cost(&[entry.example; 10]) - empty) / 10.0;
        println!(
            "{:12} {nanos:6.1} ns/sample  {:.3}%",
            entry.code,
            nanos * 48e-4
        );
    }
}

/// What sounding and sleeping copies of a poly voice cost.
#[test]
#[ignore]
fn poly_cost() {
    use squigs::{audio::Engine, parser::Kind};
    for voices in [1u8, 8] {
        for notes in [0u8, 1, 2, 4, 8] {
            let mut project = squigs::boards::poly_keyboard();
            let frame = project.elements.iter_mut().find(|e| e.group.is_some());
            frame.unwrap().group.as_mut().unwrap().voices = voices;
            let graph = Graph::from_project(&project);
            let keyboard = graph.nodes.iter().find(|n| n.module.kind == Kind::Keyboard);
            let mut engine = Engine::new(&graph, 48_000.0);
            let monitor = engine.monitor(keyboard.unwrap().id).unwrap();
            monitor.hold((0..notes).map(|n| (48 + 3 * n, 0.8)));
            monitor.play_note((notes > 0).then_some(48), 0.8);
            for _ in 0..48_000 {
                engine.sample_stereo(true, false);
            }
            let start = std::time::Instant::now();
            for _ in 0..96_000 {
                std::hint::black_box(engine.sample_stereo(true, false));
            }
            println!(
                "{voices} voices, {notes} notes: {:.0} ns/sample",
                start.elapsed().as_nanos() as f32 / 96_000.0
            );
        }
    }
}

/// What keeping both sides costs.
#[test]
#[ignore]
fn stereo_cost() {
    use squigs::recipes::{assemble, audio};
    for label in ["REVERB", "DELAY", "CHORUS", "LPF", "DRIVE", "COMPRESSOR"] {
        let blocks = ["SAW", "PAN", label, "OUT"].map(|l| (l, 0.0, 0.0));
        let mut project = assemble(&blocks, &[audio(0, 1), audio(1, 2), audio(2, 3)]);
        let stereo = nanos_per_sample(&Graph::from_project(&project), false);
        for e in &mut project.elements {
            e.stereo = false;
        }
        let mono = nanos_per_sample(&Graph::from_project(&project), false);
        println!("{label}: mono {mono:.0}, stereo {stereo:.0} ns/sample");
    }
}

//! No signal at any parameter or input may panic: that would take the app down.
use squigs::{
    audio::Engine,
    catalog,
    graph::Graph,
    model::{Drawing, Endpoint, Mapping, Project, INK},
    parser::{Output, Param},
};

fn run(example: &str, param: Option<Param>, value: &str) {
    let mut p = Project::empty();
    let mut add = |text: &str| {
        p.add(
            Drawing::Rectangle {
                position: [0.0; 2],
                size: [100.0; 2],
                text: text.into(),
            },
            INK,
        )
    };
    let (source, target) = (add(&format!("DC\nVALUE {value}")), add(example));
    let end = |id, parameter| Endpoint {
        position: [0.0; 2],
        attached: Some(id),
        output: Output::Main,
        parameter,
    };
    let wire = p.add(
        Drawing::Arrow {
            from: end(source, None),
            to: end(target, param),
        },
        INK,
    );
    p.element_mut(wire).unwrap().mapping = Mapping::Replace;
    let mut engine = Engine::new(&Graph::from_project(&p), 48_000.0);
    for i in 0..400 {
        let x = engine.sample(true, i % 100 < 50);
        assert!(x.is_finite(), "{example} {param:?} {value}");
    }
}

#[test]
fn hostile_signals_never_panic() {
    for entry in catalog::MODULES {
        for value in [
            "0",
            "-0.00000001",
            "0.99999999",
            "1",
            "-1",
            "32",
            "-1e10",
            "1e10",
            "1e38",
            "-1e38",
        ] {
            for &param in entry.kind.parameters() {
                run(entry.example, Some(param), value);
            }
            if entry.kind.has_input() {
                run(entry.example, None, value);
            }
        }
    }
}

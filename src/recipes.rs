//! The Library's patch recipes as wired patches that can be dropped on the canvas.
use crate::{
    model::{Drawing, Endpoint, Id, Mapping, Point, Project, CONTROL, INK},
    parser::{Output, Param},
};
use Mapping::{Linear, Octaves, Replace};
use Output::{Gate, Main};

/// A box: text, column and row.
pub type Block<'a> = (&'a str, f32, f32);
/// A cable: from, output, to, parameter, amount, mapping.
pub type Wire = (usize, Output, usize, Option<Param>, f32, Mapping);

const COLUMN: f32 = 250.0;
const ROW: f32 = 215.0;

struct Recipe {
    title: &'static str,
    blocks: &'static [Block<'static>],
    wires: &'static [Wire],
}

pub const fn audio(from: usize, to: usize) -> Wire {
    (from, Main, to, None, 1.0, Linear)
}
pub const fn control(from: usize, to: usize, param: Param, amount: f32) -> Wire {
    (from, Main, to, Some(param), amount, Linear)
}

const RECIPES: &[Recipe] = &[
    Recipe {
        title: "LPG plucks",
        blocks: &[
            ("OSC\n110 Hz\nSAW\nAMP 0.6", 0.0, 0.0),
            ("LPG\nGATE 0\nRELEASE 180 ms", 1.0, 0.0),
            ("OUT\nGAIN 0.6", 2.0, 0.0),
            ("CLOCK\n3 Hz", -1.0, 1.0),
            ("GATELENGTH\nTIME 5 ms", 0.0, 1.0),
        ],
        wires: &[
            audio(0, 1),
            audio(1, 2),
            audio(3, 4),
            control(4, 1, Param::Gate, 1.0),
        ],
    },
    Recipe {
        title: "Four-channel mixer",
        blocks: &[
            ("OSC\n110 Hz\nSAW\nAMP 0.2", 0.0, 0.0),
            ("OSC\n164.8 Hz\nAMP 0.3", 0.0, 1.0),
            ("NOISE\nAMP 0.05", 0.0, 2.0),
            ("COMB\nTIME 4 ms\nFEEDBACK 0.9", 0.0, 3.0),
            ("MIX\nGAIN 0.7", 1.4, 1.0),
            ("OUT\nGAIN 0.6", 2.8, 1.0),
        ],
        wires: &[
            audio(0, 4),
            control(1, 4, Param::Operand, 1.0),
            control(2, 4, Param::InputC, 1.0),
            audio(2, 3),
            control(3, 4, Param::InputD, 1.0),
            audio(4, 5),
        ],
    },
    Recipe {
        title: "Phase motion",
        blocks: &[
            ("OSC\n110 Hz\nSAW\nAMP 0.3", 0.0, 0.0),
            ("APF\nCUTOFF 800", 0.0, 1.0),
            ("MIX\nGAIN 0.6", 1.4, 0.0),
            ("OUT\nGAIN 0.7", 2.8, 0.0),
            ("LFO\n0.3 Hz\nSINE", 0.0, 2.0),
        ],
        wires: &[
            audio(0, 2),
            audio(0, 1),
            control(1, 2, Param::Operand, 1.0),
            audio(2, 3),
            control(4, 1, Param::Cutoff, 600.0),
        ],
    },
    Recipe {
        title: "Sound controls sound",
        blocks: &[
            ("NOISE\nAMP 0.5", 0.0, 1.0),
            ("FOLLOWER\nGAIN 2", 1.0, 1.0),
            ("OSC\n110 Hz\nSAW\nAMP 0.5", 0.0, 0.0),
            ("LPG\nGATE 0", 1.0, 0.0),
            ("OUT\nGAIN 0.6", 2.0, 0.0),
        ],
        wires: &[
            audio(0, 1),
            control(1, 3, Param::Gate, 1.0),
            audio(2, 3),
            audio(3, 4),
        ],
    },
    Recipe {
        title: "Random movement",
        blocks: &[
            ("RANDOM\n2 Hz", 0.0, 2.0),
            ("OFFSET\nGAIN 0.5\nVALUE 0.5", 1.0, 2.0),
            ("OSC\n110 Hz\nSAW\nAMP 0.3", 0.0, 0.0),
            ("OSC\n220 Hz\nAMP 0.4", 0.0, 1.0),
            ("XFADE", 1.0, 0.0),
            ("OUT\nGAIN 0.6", 2.0, 0.0),
        ],
        wires: &[
            audio(0, 1),
            (1, Main, 4, Some(Param::Mix), 1.0, Replace),
            audio(2, 4),
            control(3, 4, Param::Operand, 1.0),
            audio(4, 5),
        ],
    },
    Recipe {
        title: "A painted melody",
        blocks: &[
            ("CLOCK\n4 Hz", -0.4, 0.0),
            (
                "STEPS\nMODE NOTES\nVALUES C3 E3 G3 B3 A3 G3 E3 D3\nGATES 1 1 1 0 1 1 1 1",
                0.6,
                0.0,
            ),
            ("ADSR\nA 5 ms\nD 120 ms\nS 0.3\nR 100 ms", 2.4, 1.0),
            ("OSC\nFREQ 0\nSAW\nAMP 0.3", 2.4, 0.0),
            ("VCA\nGAIN 0", 3.5, 0.0),
            ("OUT\nGAIN 0.7", 4.5, 0.0),
        ],
        wires: &[
            control(0, 1, Param::ClockInput, 1.0),
            (1, Main, 3, Some(Param::Frequency), 1.0, Replace),
            (1, Gate, 2, Some(Param::Gate), 1.0, Linear),
            control(2, 4, Param::Amplitude, 1.0),
            audio(3, 4),
            audio(4, 5),
        ],
    },
    Recipe {
        title: "Time as a signal",
        blocks: &[
            ("CLOCK\n1 Hz", 0.0, 1.0),
            (
                "CURVE\nFREQ 0\nPOINTS 0 0.2 0.9 0.4 -0.6 -0.2 0.5 0.1",
                1.0,
                1.0,
            ),
            ("OSC\n110 Hz\nSAW\nAMP 0.4", 1.0, 0.0),
            ("LPF\n900 Hz\nQ 2", 2.4, 0.0),
            ("OUT\nGAIN 0.6", 3.4, 0.0),
        ],
        wires: &[
            (0, Output::Phase, 1, Some(Param::Position), 1.0, Replace),
            control(1, 3, Param::Cutoff, 800.0),
            audio(2, 3),
            audio(3, 4),
        ],
    },
    Recipe {
        title: "A rhythm from sound",
        blocks: &[
            ("OSC\n8 Hz\nAMP 1", 0.0, 0.0),
            ("COMPARE\nTHRESHOLD 0", 1.0, 0.0),
            ("DIVIDER\nRATIO 2", 2.0, 0.0),
            ("GATELENGTH\nTIME 60 ms", 3.0, 0.0),
            ("ADSR\nA 2 ms\nD 80 ms\nS 0\nR 60 ms", 3.0, 1.0),
            ("NOISE\nAMP 0.4", 2.0, 2.0),
            ("VCA\nGAIN 0", 3.0, 2.0),
            ("OUT\nGAIN 0.6", 4.0, 2.0),
        ],
        wires: &[
            audio(0, 1),
            audio(1, 2),
            audio(2, 3),
            control(3, 4, Param::Gate, 1.0),
            control(4, 6, Param::Amplitude, 1.0),
            audio(5, 6),
            audio(6, 7),
        ],
    },
    Recipe {
        title: "A first voice",
        blocks: &[
            ("OSC\n110 Hz\nSAW", 0.0, 0.0),
            ("LPF\n800 Hz\nQ 0.7", 1.0, 0.0),
            ("OUT\nGAIN 0.8", 2.0, 0.0),
            ("LFO\n0.3 Hz\nSINE", 0.0, 1.0),
        ],
        wires: &[
            audio(0, 1),
            audio(1, 2),
            control(3, 1, Param::Cutoff, 600.0),
        ],
    },
    Recipe {
        title: "A note with an envelope",
        blocks: &[
            ("OSC\n220 Hz\nSAW", 0.0, 0.0),
            ("VCA\nGAIN 0", 1.0, 0.0),
            ("OUT\nGAIN 0.8", 2.0, 0.0),
            ("CLOCK\n1 Hz", -0.3, 1.0),
            ("ADSR\nA 20 ms\nD 200 ms\nS 0.5\nR 300 ms", 0.8, 1.0),
        ],
        wires: &[
            audio(0, 1),
            audio(1, 2),
            control(3, 4, Param::Gate, 1.0),
            control(4, 1, Param::Amplitude, 1.0),
        ],
    },
    Recipe {
        title: "Stepped random filter",
        blocks: &[
            ("OSC\n110 Hz\nSAW", 0.0, 0.0),
            ("LPF\n1200 Hz\nQ 3", 2.0, 0.0),
            ("OUT\nGAIN 0.6", 3.0, 0.0),
            ("NOISE\nAMP 1", 0.0, 1.0),
            ("HOLD\nRATE 4 Hz", 1.0, 1.0),
            ("SLEW\nTIME 40 ms", 2.0, 1.0),
        ],
        wires: &[
            audio(0, 1),
            audio(1, 2),
            audio(3, 4),
            audio(4, 5),
            (5, Main, 1, Some(Param::Cutoff), 1.5, Octaves),
        ],
    },
    Recipe {
        title: "A pulsing texture",
        blocks: &[
            ("NOISE\nAMP 0.5", 0.0, 0.0),
            ("BPF\n1200 Hz\nQ 3", 1.0, 0.0),
            ("VCA\nGAIN 0", 2.0, 0.0),
            ("DELAY\nTIME 300 ms\nMIX 0.4", 3.0, 0.0),
            ("OUT\nGAIN 1", 4.0, 0.0),
            ("CLOCK\n2 Hz\nWIDTH 0.2", 1.0, 1.0),
        ],
        wires: &[
            audio(0, 1),
            audio(1, 2),
            audio(2, 3),
            audio(3, 4),
            control(5, 2, Param::Amplitude, 1.0),
        ],
    },
    Recipe {
        title: "Folded metal",
        blocks: &[
            ("OSC\n110 Hz\nAMP 0.8", 0.0, 0.0),
            ("FOLD\nDRIVE 4\nGAIN 0.4", 1.0, 0.0),
            ("RING\n170 Hz", 2.0, 0.0),
            ("OUT\nGAIN 0.7", 3.0, 0.0),
            ("LFO\n0.2 Hz\nSINE", 0.0, 1.0),
        ],
        wires: &[
            audio(0, 1),
            audio(1, 2),
            audio(2, 3),
            control(4, 1, Param::Drive, 2.0),
        ],
    },
    Recipe {
        title: "Opposite motion",
        blocks: &[
            ("LFO\n0.4 Hz\nSINE", 0.0, 1.0),
            ("INVERT", 1.0, 1.0),
            ("LPF\n900 Hz\nQ 1", 1.0, 0.0),
            ("OSC\n110 Hz\nSAW", 0.0, 0.0),
            ("OUT\nGAIN 0.8", 2.0, 0.0),
        ],
        wires: &[
            audio(0, 1),
            control(1, 2, Param::Cutoff, 700.0),
            audio(3, 2),
            audio(2, 4),
        ],
    },
];

/// The wired patch for a recipe of `catalog::RECIPES`.
pub fn build(title: &str) -> Option<Project> {
    let recipe = RECIPES.iter().find(|r| r.title == title)?;
    let mut p = assemble(recipe.blocks, recipe.wires);
    p.title = recipe.title.into();
    Some(p)
}

/// A patch of labels on a grid of columns and rows.
pub fn assemble(blocks: &[Block<'_>], wires: &[Wire]) -> Project {
    let mut p = Project::empty();
    let ids: Vec<Id> = blocks
        .iter()
        .map(|(text, column, row)| {
            let id = p.add(
                Drawing::Rectangle {
                    position: [column * COLUMN, row * ROW],
                    size: size(text),
                    text: (*text).into(),
                },
                INK,
            );
            let e = p.element_mut(id).unwrap();
            e.compact = true;
            e.exposed = Some(vec![]);
            id
        })
        .collect();
    for (from, output, to, param, amount, mapping) in wires {
        let end = |id, output, parameter| Endpoint {
            position: [0.0; 2],
            attached: Some(id),
            output,
            parameter,
        };
        let wire = p.add(
            Drawing::Arrow {
                from: end(ids[*from], *output, None),
                to: end(ids[*to], Main, *param),
            },
            if param.is_some() { CONTROL } else { INK },
        );
        let e = p.element_mut(wire).unwrap();
        e.amount = *amount;
        e.mapping = *mapping;
        e.stereo = true;
        if let Some(param) = param {
            let shown = p.element_mut(ids[*to]).unwrap().exposed.as_mut().unwrap();
            if !shown.contains(param) {
                shown.push(*param);
            }
        }
    }
    p
}

fn size(text: &str) -> Point {
    match text.lines().next().unwrap_or("") {
        "KEYBOARD" => crate::catalog::module_size(crate::parser::Kind::Keyboard),
        "PIANO ROLL" => crate::catalog::module_size(crate::parser::Kind::PianoRoll),
        "STEPS" => [360.0, 170.0],
        "CURVE" => [300.0, 150.0],
        "ADSR" => [230.0, 130.0],
        "MIX" => [270.0, 150.0],
        _ => [150.0, 80.0],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{audio::Engine, catalog, graph::Graph, project};

    #[test]
    fn every_recipe_is_wired_and_sounds() {
        assert_eq!(RECIPES.len(), catalog::RECIPES.len());
        for (title, _) in catalog::RECIPES {
            let p = build(title).unwrap_or_else(|| panic!("no patch for {title}"));
            assert_eq!(
                project::decode(&serde_json::to_string(&p).unwrap()).unwrap(),
                p
            );
            let graph = Graph::from_project(&p);
            assert!(graph.warnings.is_empty(), "{title}: {:?}", graph.warnings);
            let wires = p
                .elements
                .iter()
                .filter(|e| matches!(e.drawing, Drawing::Arrow { .. }))
                .count();
            assert_eq!(graph.edges.len(), wires, "{title}");
            let mut engine = Engine::new(&graph, 48_000.0);
            let (mut sum, mut peak) = (0.0f32, 0.0f32);
            for _ in 0..96_000 {
                let x = engine.sample(true, false);
                sum += x * x;
                peak = peak.max(x.abs());
            }
            let rms = (sum / 96_000.0).sqrt();
            assert!((0.01..0.4).contains(&rms), "{title}: rms {rms}");
            assert!(peak < crate::limiter::CEILING, "{title}: peak {peak}");
        }
    }

    #[test]
    fn recipe_boxes_do_not_overlap() {
        for (title, _) in catalog::RECIPES {
            let p = build(title).unwrap();
            let boxes: Vec<_> = p
                .elements
                .iter()
                .filter_map(|e| match &e.drawing {
                    Drawing::Rectangle { position, size, .. } => Some((*position, *size)),
                    _ => None,
                })
                .collect();
            for (i, (p, s)) in boxes.iter().enumerate() {
                for (q, t) in &boxes[..i] {
                    let apart = p[0] + s[0] < q[0]
                        || q[0] + t[0] < p[0]
                        || p[1] + s[1] < q[1]
                        || q[1] + t[1] < p[1];
                    assert!(apart, "{title}: {p:?} {q:?}");
                }
            }
        }
    }
}

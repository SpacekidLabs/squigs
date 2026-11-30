//! Example boards that are assembled from labels and cables.
use crate::{
    model::{Project, INK, PARAMETER},
    parser::{Output, Param},
    recipes::{assemble, audio, control, Wire},
};

pub type Board = (&'static str, fn() -> Project);
/// Every board in the Library, besides the ones built by their own modules.
pub const BOARDS: &[Board] = &[("Drum machine", drums), ("Noise and chaos", chaos)];

fn finish(mut p: Project, title: &str, hint: &str) -> Project {
    p.title = title.into();
    p.note(title, [0.0, -230.0], 44.0, INK);
    p.note(hint, [4.0, -165.0], 22.0, PARAMETER);
    p
}
const fn output(from: usize, output: Output, to: usize) -> Wire {
    (from, output, to, None, 1.0, crate::model::Mapping::Linear)
}

fn drums() -> Project {
    let p = assemble(
        &[
            ("CLOCK\nBPM 480", 0.0, 1.0),
            (
                "STEPS\nLENGTH 16\nGATES 1 0 0 0 0 0 1 0 0 0 1 0 0 0 0 0\nROW 0 0 0 0 1 0 0 0 0 0 0 0 1 0 0 1\nROW 1 0 1 1 1 0 1 0 1 0 1 1 1 0 1 1",
                0.9,
                1.0,
            ),
            ("KICK\nFREQ 48\nDECAY 400 ms", 3.0, 0.0),
            ("SNARE", 3.0, 1.0),
            ("HAT\nGAIN 0.5", 3.0, 2.0),
            ("RANDOM\n4 Hz\nGAIN 0.06", 1.8, 2.6),
            ("MIX", 4.2, 0.8),
            ("OUT\nGAIN 0.7", 5.7, 0.8),
        ],
        &[
            control(0, 1, Param::ClockInput, 1.0),
            audio(1, 2),
            output(1, Output::Row2, 3),
            output(1, Output::Row3, 4),
            control(5, 4, Param::Decay, 1.0),
            audio(2, 6),
            control(3, 6, Param::Operand, 1.0),
            control(4, 6, Param::InputC, 1.0),
            audio(6, 7),
        ],
    );
    finish(
        p,
        "Drum machine",
        "Paint the three rows: KICK, SNARE and HAT. A random voltage moves the hat's decay.",
    )
}

fn chaos() -> Project {
    let p = assemble(
        &[
            ("LOGISTIC\n5 Hz\nDEPTH 0.95", 0.0, 0.0),
            ("OFFSET\nVALUE 1.2", 0.9, 0.0),
            ("QUANTIZER\nMODE HZ\nSCALE MINOR\nROOT 2", 1.9, 0.0),
            ("GENDY\nDEPTH 0.05\nSPREAD 0.02\nGAIN 0.25", 3.1, 0.0),
            ("LORENZ\n0.4 Hz", 0.0, 1.0),
            ("COLOR NOISE\nBRIGHTNESS 0\nGAIN 0.3", 1.9, 1.0),
            ("BPF\n700 Hz\nQ 4\nMODEL GRIT", 3.1, 1.0),
            ("DUST\nDENSITY 6", 0.0, 2.0),
            ("MODAL\n330 Hz\nDECAY 800 ms", 1.9, 2.0),
            ("CRACKLE\nDEPTH 0.9\nGAIN 0.05", 3.1, 2.0),
            ("MIX", 4.6, 0.8),
            ("OUT\nGAIN 0.7", 6.1, 0.8),
        ],
        &[
            audio(0, 1),
            (
                1,
                Output::Main,
                2,
                None,
                110.0,
                crate::model::Mapping::Linear,
            ),
            (
                2,
                Output::Main,
                3,
                Some(Param::Frequency),
                1.0,
                crate::model::Mapping::Replace,
            ),
            (
                4,
                Output::Main,
                6,
                Some(Param::Cutoff),
                2.0,
                crate::model::Mapping::Octaves,
            ),
            audio(5, 6),
            audio(7, 8),
            audio(3, 10),
            control(6, 10, Param::Operand, 1.0),
            control(8, 10, Param::InputC, 1.0),
            control(9, 10, Param::InputD, 1.0),
            audio(10, 11),
        ],
    );
    finish(
        p,
        "Noise and chaos",
        "A logistic map picks the notes, a Lorenz attractor sweeps the noise, dust strikes the resonator.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{audio::Engine, graph::Graph, project};

    #[test]
    fn every_board_is_wired_valid_and_sounds() {
        for (title, build) in BOARDS {
            let p = build();
            assert_eq!(
                project::decode(&serde_json::to_string(&p).unwrap()).unwrap(),
                p
            );
            let graph = Graph::from_project(&p);
            assert!(graph.warnings.is_empty(), "{title}: {:?}", graph.warnings);
            let mut engine = Engine::new(&graph, 48_000.0);
            let (mut sum, mut peak) = (0.0f32, 0.0f32);
            for _ in 0..144_000 {
                for x in engine.sample_stereo(true, false) {
                    assert!(x.is_finite());
                    sum += x * x * 0.5;
                    peak = peak.max(x.abs());
                }
            }
            let rms = (sum / 144_000.0).sqrt();
            assert!((0.02..0.4).contains(&rms), "{title}: rms {rms}");
            assert!(peak < crate::limiter::CEILING, "{title}: peak {peak}");
        }
    }
}

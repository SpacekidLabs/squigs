//! Example boards that are assembled from labels and cables.
use crate::{
    model::{Project, INK, PARAMETER},
    parser::{Output, Param},
    recipes::{assemble, audio, control, Wire},
};

pub type Board = (&'static str, fn() -> Project);
/// Every board in the Library, besides the ones built by their own modules.
pub const BOARDS: &[Board] = &[
    ("Drum machine", drums),
    ("Noise and chaos", chaos),
    ("Four bodies", bodies),
    ("Poly voice", poly_demo),
];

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

fn bodies() -> Project {
    const REPLACE: crate::model::Mapping = crate::model::Mapping::Replace;
    const fn into(from: usize, output: Output, to: usize, param: Param) -> Wire {
        (from, output, to, Some(param), 1.0, REPLACE)
    }
    let p = assemble(
        &[
            (
                "STEPS\n4 Hz\nMODE NOTES\nVALUES C4 E4 G4 B4 A4 G4 E4 D4\nGATES 1 0 1 1 0 1 1 1",
                0.0,
                0.0,
            ),
            ("STRUCK\nDECAY 600 ms\nMATERIAL 0.7", 2.4, 0.0),
            (
                "STEPS\n3 Hz\nMODE NOTES\nVALUES C3 G3 E3 G3 A2 E3 C3 E3\nGATES 1 1 1 0 1 1 1 1",
                0.0,
                1.0,
            ),
            ("PLUCKED\nDECAY 1.5 s\nGAIN 0.8", 2.4, 1.0),
            (
                "STEPS\n0.5 Hz\nMODE NOTES\nVALUES C2 A1 F1 G1\nLENGTH 4\nWIDTH 0.9",
                0.0,
                2.0,
            ),
            ("BOWED\nGAIN 0.9", 2.4, 2.0),
            (
                "STEPS\n0.25 Hz\nMODE NOTES\nVALUES G4 E4 A4 B4\nLENGTH 4\nWIDTH 0.6",
                0.0,
                3.0,
            ),
            ("BLOWN\nGAIN 0.35", 2.4, 3.0),
            ("MIX\nGAIN 0.45", 4.0, 1.2),
            ("REVERB\nMIX 0.2", 5.2, 1.2),
            ("OUT\nGAIN 0.7", 6.4, 1.2),
        ],
        &[
            into(0, Output::Main, 1, Param::Frequency),
            into(0, Output::Trigger, 1, Param::Trigger),
            into(2, Output::Main, 3, Param::Frequency),
            into(2, Output::Trigger, 3, Param::Trigger),
            into(4, Output::Main, 5, Param::Frequency),
            into(4, Output::Gate, 5, Param::Gate),
            into(6, Output::Main, 7, Param::Frequency),
            into(6, Output::Gate, 7, Param::Gate),
            audio(1, 8),
            control(3, 8, Param::Operand, 1.0),
            control(5, 8, Param::InputC, 1.0),
            control(7, 8, Param::InputD, 1.0),
            audio(8, 9),
            audio(9, 10),
        ],
    );
    finish(
        p,
        "Four bodies",
        "Struck, plucked, bowed and blown. Try audio into a body, or into its Frequency.",
    )
}

/// One voice in a frame, played by a PIANO ROLL.
pub fn poly_demo() -> Project {
    poly(0)
}
/// The same, played by its KEYBOARD.
pub fn poly_keyboard() -> Project {
    poly(5)
}
fn poly(source: usize) -> Project {
    const REPLACE: crate::model::Mapping = crate::model::Mapping::Replace;
    const fn into(from: usize, output: Output, to: usize, param: Param) -> Wire {
        (from, output, to, Some(param), 1.0, REPLACE)
    }
    let mut p = assemble(
        &[
            (
                "PIANO ROLL\n2 Hz\nLENGTH 16\nROOT 48\nNOTE 0 4 C4 0.7\nNOTE 0 4 E4 0.7\nNOTE 0 4 G4 0.7\nNOTE 4 4 A3 0.7\nNOTE 4 4 C4 0.7\nNOTE 4 4 E4 0.7\nNOTE 8 4 F3 0.7\nNOTE 8 4 A3 0.7\nNOTE 8 4 C4 0.7\nNOTE 12 4 G3 0.7\nNOTE 12 4 B3 0.7\nNOTE 12 4 D4 0.7",
                0.0,
                0.0,
            ),
            ("SAW\nAMP 0.12", 5.0, 0.0),
            ("LPF\n500 Hz\nQ 2\nMODEL LADDER", 6.2, 0.0),
            ("VCA\nGAIN 0", 7.4, 0.0),
            (
                "ADSR\nATTACK 20 ms\nDECAY 400 ms\nSUSTAIN 0.5\nRELEASE 400 ms",
                5.0,
                1.3,
            ),
            ("KEYBOARD", 0.0, 4.6),
            ("OUT\nGAIN 0.7", 9.5, 0.0),
            ("LFO\n0.2 Hz", 5.0, 4.0),
        ],
        &[
            into(source, Output::Main, 1, Param::Frequency),
            into(source, Output::Gate, 4, Param::Gate),
            audio(1, 2),
            control(4, 2, Param::Cutoff, 1500.0),
            control(7, 2, Param::Cutoff, 200.0),
            audio(2, 3),
            into(4, Output::Main, 3, Param::Amplitude),
            audio(3, 6),
        ],
    );
    let frame = p.frame_around(&[2, 3, 4, 5].into(), "VOICE").unwrap();
    p.element_mut(frame).unwrap().group.as_mut().unwrap().voices = 8;
    finish(
        p,
        "Poly voice",
        "One voice is wired; its frame plays up to eight. Connect the KEYBOARD instead and play chords.",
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

//! Example boards that are assembled from labels and cables.
use crate::{
    lines::Role,
    model::{Drawing, Endpoint, Id, Mapping, Point, Project, CONTROL, INK, PARAMETER},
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
    ("Drawn sounds", drawn),
    ("Drawn timbres", timbres),
    ("Synth and filters", synth),
    ("Boxes in boxes", frames),
    ("Left and right", sides),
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

/// A freehand line from a formula: x and y from 0, left and top, to 1.
fn line(p: &mut Project, at: Point, size: Point, shape: impl Fn(f32) -> f32) -> Id {
    let points = (0..=120)
        .map(|i| {
            let x = i as f32 / 120.0;
            [at[0] + x * size[0], at[1] + (1.0 - shape(x)) * size[1]]
        })
        .collect();
    p.add(Drawing::Freehand { points }, INK)
}
fn cable(
    p: &mut Project,
    from: Id,
    output: Output,
    to: Id,
    parameter: Option<Param>,
    amount: f32,
    mapping: Mapping,
) {
    let end = |id, output, parameter| Endpoint {
        position: [0.0; 2],
        attached: Some(id),
        output,
        parameter,
    };
    let drawing = Drawing::Arrow {
        from: end(from, output, None),
        to: end(to, Output::Main, parameter),
    };
    let id = p.add(drawing, if parameter.is_some() { CONTROL } else { INK });
    let e = p.element_mut(id).unwrap();
    e.amount = amount;
    e.mapping = mapping;
    e.stereo = true;
    if let (Some(param), Some(shown)) = (
        parameter,
        p.element_mut(to).and_then(|e| e.exposed.as_mut()),
    ) {
        if !shown.contains(&param) {
            shown.push(param);
        }
    }
}

/// Each role a line can have: a wave, a motion, a filter and a fader.
fn drawn() -> Project {
    use Mapping::{Linear, Replace};
    let mut p = assemble(
        &[
            (
                "STEPS\n3 Hz\nMODE NOTES\nVALUES C3 E3 G3 B3 A3 G3 E3 D3\nGATES 1 1 0 1 1 0 1 1",
                0.0,
                0.6,
            ),
            ("VCA\nGAIN 0", 4.2, 0.1),
            ("REVERB\nMIX 0\nRELEASE 3 s", 5.4, 0.1),
            ("OUT", 6.6, 0.1),
        ],
        &[audio(1, 2), audio(2, 3)],
    );
    let wave = line(&mut p, [470.0, 0.0], [220.0, 110.0], |x| {
        if x < 0.6 {
            0.5 + 0.5 * (x * 14.0).sin() * (1.0 - x)
        } else {
            1.0 - (x - 0.6) * 2.0
        }
    });
    let motion = line(&mut p, [470.0, 260.0], [260.0, 110.0], |x| {
        if x < 0.04 {
            x / 0.04
        } else {
            (1.0 - x).powi(2) * (0.8 + 0.2 * (x * 40.0).cos())
        }
    });
    let filter = line(&mut p, [780.0, 0.0], [200.0, 110.0], |x| {
        (1.0 - 0.9 * (x - 0.4).max(0.0)) * (0.92 + 0.08 * (x * 25.0).cos())
    });
    let from = [1330.0, 400.0];
    let fader = p.add(
        Drawing::Line {
            from,
            to: [from[0], 250.0],
        },
        INK,
    );
    let frequency = Some(Param::Frequency);
    cable(&mut p, 1, Output::Main, wave, frequency, 1.0, Replace);
    let trigger = Some(Param::Trigger);
    cable(&mut p, 1, Output::Trigger, motion, trigger, 1.0, Replace);
    cable(&mut p, wave, Output::Main, filter, None, 1.0, Linear);
    cable(&mut p, filter, Output::Main, 2, None, 1.0, Linear);
    let gain = Some(Param::Amplitude);
    cable(&mut p, motion, Output::Main, 2, gain, 1.0, Linear);
    cable(
        &mut p,
        fader,
        Output::Main,
        3,
        Some(Param::Mix),
        0.7,
        Linear,
    );
    p.update_lines();
    p.element_mut(wave).unwrap().line.as_mut().unwrap().text = "LINE WAVE\nGAIN 1".into();
    p.element_mut(motion).unwrap().line.as_mut().unwrap().text = "LINE MOTION\nTIME 450 ms".into();
    p.element_mut(fader).unwrap().line.as_mut().unwrap().text = "FADER\nVALUE 0.3".into();
    finish(
        p,
        "Drawn sounds",
        "Every line here sounds: one is the wave, one its loudness, one a filter, the straight one the reverb. Draw your own (P) and recable.",
    )
}

/// Lines as a set of partials, and as the waves of a WAVETABLE.
fn timbres() -> Project {
    use Mapping::{Linear, Replace};
    let mut p = assemble(
        &[
            (
                "STEPS\n1 Hz\nMODE NOTES\nVALUES C2 G2 A2 F2\nLENGTH 4",
                0.0,
                0.4,
            ),
            ("LFO\n0.13 Hz", 2.3, 1.8),
            ("WAVETABLE\nGAIN 0.4", 3.6, 0.9),
            ("MIX\nGAIN 0.5", 4.9, 0.4),
            ("CHORUS", 6.0, 0.4),
            ("OUT\nGAIN 0.6", 7.1, 0.4),
        ],
        &[
            (0, Output::Main, 2, Some(Param::Frequency), 4.0, Replace),
            control(1, 2, Param::Position, 0.5),
            (2, Output::Main, 3, Some(Param::Operand), 1.0, Linear),
            audio(3, 4),
            audio(4, 5),
        ],
    );
    let partials = line(&mut p, [500.0, -60.0], [260.0, 100.0], |x| {
        (1.0 - x).powi(3) * (0.6 + 0.4 * (x * 60.0).cos())
    });
    let drawn = p.element_mut(partials).unwrap();
    drawn.line = Some(crate::lines::Line {
        chosen: Some(Role::Partials),
        ..Default::default()
    });
    let frequency = Some(Param::Frequency);
    cable(&mut p, 1, Output::Main, partials, frequency, 1.0, Replace);
    cable(&mut p, partials, Output::Main, 4, None, 0.5, Linear);
    let shapes: [fn(f32) -> f32; 3] = [
        |x| 0.5 + 0.5 * (x * std::f32::consts::TAU).sin(),
        |x| if x < 0.3 { x / 0.3 } else { (1.0 - x) / 0.7 },
        |x| 0.5 + 0.5 * (x * 18.0).sin() * (1.0 - x),
    ];
    for (i, shape) in shapes.into_iter().enumerate() {
        let wave = line(
            &mut p,
            [500.0, 140.0 + 120.0 * i as f32],
            [180.0, 80.0],
            shape,
        );
        cable(&mut p, wave, Output::Main, 3, None, 1.0, Linear);
    }
    p.update_lines();
    finish(
        p,
        "Drawn timbres",
        "The upper line is the loudness of 64 partials. The lower three are the waves the WAVETABLE moves through.",
    )
}

fn synth() -> Project {
    const REPLACE: Mapping = Mapping::Replace;
    let p = assemble(
        &[
            (
                "STEPS\n6 Hz\nMODE NOTES\nVALUES C3 C3 G2 C3 E3 C3 G3 A#2\nGATES 1 0 1 1 0 1 1 1",
                0.0,
                0.0,
            ),
            (
                "SYNTH\nSAW\nCUTOFF 300\nQ 4\nDEPTH 0.6\nATTACK 5 ms\nDECAY 180 ms\nSUSTAIN 0.2\nRELEASE 200 ms\nGAIN 0.6",
                2.2,
                0.0,
            ),
            ("OSC\n55 Hz\nSAW\nAMP 0.3", 0.0, 1.3),
            ("LPF\n300 Hz\nQ 8\nMODEL LADDER", 2.2, 1.3),
            ("LFO\n0.2 Hz", 1.1, 1.9),
            ("COLOR NOISE\nGAIN 0.15", 0.0, 2.5),
            ("BPF\n900 Hz\nQ 6\nMODEL GRIT", 2.2, 2.5),
            ("MIX\nGAIN 0.6", 3.7, 0.9),
            ("OUT\nGAIN 0.7", 5.0, 0.9),
        ],
        &[
            (0, Output::Main, 1, Some(Param::Frequency), 1.0, REPLACE),
            (0, Output::Gate, 1, Some(Param::Gate), 1.0, REPLACE),
            audio(2, 3),
            (4, Output::Main, 3, Some(Param::Cutoff), 1.5, Mapping::Octaves),
            audio(5, 6),
            (4, Output::Main, 6, Some(Param::Cutoff), -1.5, Mapping::Octaves),
            audio(1, 7),
            control(3, 7, Param::Operand, 0.7),
            control(6, 7, Param::InputC, 0.7),
            audio(7, 8),
        ],
    );
    finish(
        p,
        "Synth and filters",
        "SYNTH is a whole voice in a box. Below it a LADDER and a GRIT filter; double-click one to change its model. A MIDI keyboard plays a KEYBOARD box.",
    )
}

/// A voice that is closed into a box, inside a frame that is open.
fn frames() -> Project {
    const REPLACE: Mapping = Mapping::Replace;
    let mut p = assemble(
        &[
            (
                "STEPS\n4 Hz\nMODE NOTES\nVALUES C4 D#4 G4 A#4 C5 G4 F4 D#4\nGATES 1 1 1 0 1 1 0 1",
                0.0,
                0.4,
            ),
            ("PLUCKED\nDECAY 900 ms", 2.4, 0.4),
            ("LPF\n1800 Hz\nQ 2", 3.6, 0.4),
            ("DELAY\nTIME 375 ms\nFEEDBACK 0.4\nMIX 0.35", 5.6, 0.4),
            ("OUT\nGAIN 0.7", 8.0, 0.4),
        ],
        &[
            (0, Output::Main, 1, Some(Param::Frequency), 1.0, REPLACE),
            (0, Output::Trigger, 1, Some(Param::Trigger), 1.0, REPLACE),
            audio(1, 2),
            audio(2, 3),
            audio(3, 4),
        ],
    );
    let voice = p.frame_around(&[2, 3].into(), "VOICE").unwrap();
    p.frame_around(&[2, 3, 4, voice].into(), "VOICE WITH ECHO")
        .unwrap();
    p.toggle_frame(voice);
    finish(
        p,
        "Boxes in boxes",
        "VOICE is a closed frame: select it and press C to look inside. Right-click it to keep it as a module of your own.",
    )
}

/// A stereo file and two panned boxes, kept apart up to OUT.
fn sides() -> Project {
    let mut bytes = std::io::Cursor::new(Vec::new());
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 24_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut wav = hound::WavWriter::new(&mut bytes, spec).unwrap();
    // Four plucks on the left, their answers on the right.
    for i in 0..48_000 {
        let t = i as f32 / 24_000.0;
        for side in 0..2 {
            let at = t + 2.0 - 0.25 * side as f32;
            let note = (at * 2.0) as usize % 4;
            let hz = [
                [196.0, 233.08, 293.66, 349.23],
                [392.0, 466.16, 293.66, 261.63],
            ][side][note];
            let env = (-(at % 0.5) * 9.0).exp() * ((at % 0.5) * 300.0).min(1.0);
            let x = (std::f32::consts::TAU * hz * t).sin() * env * 0.6;
            wav.write_sample((x * 32767.0) as i16).unwrap();
        }
    }
    wav.finalize().unwrap();
    let asset = crate::media::Asset::from_bytes(
        "Answers.wav".into(),
        "Generated Squigs demo".into(),
        bytes.into_inner(),
    )
    .unwrap();
    let mut p = assemble(
        &[
            ("SAMPLER\nLOOP 1", 0.0, 0.0),
            (
                "GRANULAR\nSPEED 0.2\nGRAINSIZE 150 ms\nDENSITY 25\nSEMITONES -12\nSPREAD 0.1",
                0.0,
                1.4,
            ),
            ("CHORUS", 1.6, 0.0),
            ("MIX\nGAIN 1.4", 2.9, 0.6),
            ("REVERB\nMIX 0.3", 4.2, 0.6),
            ("OUT", 5.5, 0.6),
        ],
        &[
            audio(0, 2),
            audio(2, 3),
            control(1, 3, Param::Operand, 0.8),
            audio(3, 4),
            audio(4, 5),
        ],
    );
    for id in [1, 2] {
        let e = p.element_mut(id).unwrap();
        e.asset = Some(asset.clone());
        if let Drawing::Rectangle { size, .. } = &mut e.drawing {
            *size = [300.0, 190.0];
        }
    }
    finish(
        p,
        "Left and right",
        "A stereo file. Its double cables carry both sides all the way to OUT. Drop your own file on a box, or add PAN.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ports outside their box or on top of one another can't be read or patched.
    #[test]
    fn every_port_is_on_its_box_and_apart_from_the_others() {
        let mut boards: Vec<(String, Project)> = BOARDS
            .iter()
            .map(|(title, build)| (title.to_string(), build()))
            .collect();
        boards.push(("Poly keyboard".into(), poly_keyboard()));
        for (title, _) in crate::catalog::RECIPES {
            boards.push((title.to_string(), crate::recipes::build(title).unwrap()));
        }
        let mut wrong = vec![];
        for (title, p) in &boards {
            for e in &p.elements {
                let (Some(module), Some((at, size))) = (e.module(), e.frame()) else {
                    continue;
                };
                if p.hidden_by(e.id).is_some() {
                    continue;
                }
                let ports: Vec<_> = module
                    .outputs()
                    .iter()
                    .filter_map(|o| Some((*o, p.output_position(e.id, *o)?)))
                    .collect();
                for (i, (output, [x, y])) in ports.iter().enumerate() {
                    if *x < at[0]
                        || *x > at[0] + size[0] + 0.1
                        || *y < at[1]
                        || *y > at[1] + size[1]
                    {
                        wrong.push(format!(
                            "{title}: {:?} {output:?} is off its box",
                            module.kind
                        ));
                    }
                    for (other, q) in &ports[..i] {
                        if (x - q[0]).hypot(y - q[1]) < 12.0 {
                            wrong.push(format!(
                                "{title}: {:?} {output:?} is on {other:?}",
                                module.kind
                            ));
                        }
                    }
                }
            }
        }
        assert!(
            wrong.is_empty(),
            "{} wrong, like {:#?}",
            wrong.len(),
            &wrong[..wrong.len().min(12)]
        );
    }
    use crate::{audio::Engine, graph::Graph, project};

    fn board(title: &str) -> (Project, Graph) {
        let p = BOARDS.iter().find(|b| b.0 == title).unwrap().1();
        let g = Graph::from_project(&p);
        (p, g)
    }
    /// What the boards are there to show is in them.
    #[test]
    fn the_boards_show_what_their_hints_say() {
        use crate::parser::Kind;
        let (p, g) = board("Drawn sounds");
        for role in [Role::Wave, Role::Motion, Role::Filter, Role::Fader] {
            assert!(p.elements.iter().any(|e| e.role() == role), "{role:?}");
        }
        assert!(g.nodes.iter().any(|n| n.module.kind == Kind::LineMotion));
        let (p, g) = board("Drawn timbres");
        assert!(p.elements.iter().any(|e| e.role() == Role::Partials));
        let table = g.nodes.iter().find(|n| n.module.kind == Kind::Wavetable);
        assert_eq!(table.unwrap().module.waves.len(), 3);
        let (p, _) = board("Boxes in boxes");
        let framed: Vec<_> = p.elements.iter().filter(|e| e.group.is_some()).collect();
        assert_eq!(framed.len(), 2);
        assert_eq!(framed.iter().filter(|e| e.is_collapsed()).count(), 1);
        let closed = framed.iter().find(|e| e.is_collapsed()).unwrap();
        assert_eq!(p.hidden().len(), 3, "two boxes and the cable between them");
        assert!(p.ports(closed.id).len() >= 3);
        let (_, g) = board("Left and right");
        assert!(g.edges.iter().all(|e| e.stereo));
        let mut engine = Engine::new(&g, 48_000.0);
        let mut apart = 0.0f32;
        for _ in 0..48_000 {
            let [l, r] = engine.sample_stereo(true, false);
            apart = apart.max((l - r).abs());
        }
        assert!(apart > 0.05, "{apart}");
        let (_, g) = board("Synth and filters");
        use crate::filters::Model;
        for model in [Model::Ladder, Model::Grit] {
            assert!(g.nodes.iter().any(|n| n.module.model == model));
        }
        assert!(g.nodes.iter().any(|n| n.module.kind == Kind::Synth));
    }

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

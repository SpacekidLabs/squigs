//! Which boxes and cables are stereo. A cable carries both sides if it may (cables of
//! older files may not), comes from something that has two, and leads to something that
//! can keep them apart on the way to an OUT. Everything else stays mono and costs what
//! mono costs.
use crate::{
    graph::{Edge, Graph},
    media::Conversion,
    parser::{Kind, Module, Output, Param},
};

/// Has two sides of its own.
fn source(m: &Module) -> bool {
    match m.kind {
        Kind::Pan => true,
        Kind::AudioFile | Kind::Sampler | Kind::Granular => {
            m.data.as_ref().is_some_and(|d| d.side.is_some())
        }
        _ => false,
    }
}
/// Works on the two sides of its input one by one.
pub fn processes(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Vca
            | Kind::Lpf
            | Kind::Hpf
            | Kind::Bpf
            | Kind::Notch
            | Kind::Apf
            | Kind::Lpg
            | Kind::Comb
            | Kind::Modal
            | Kind::Delay
            | Kind::Reverb
            | Kind::Chorus
            | Kind::Flanger
            | Kind::Phaser
            | Kind::Tremolo
            | Kind::Drive
            | Kind::Clip
            | Kind::Fold
            | Kind::Wrap
            | Kind::Rectify
            | Kind::Crush
            | Kind::Reduce
            | Kind::Ring
            | Kind::Slew
            | Kind::Invert
            | Kind::Gain
            | Kind::Mix
            | Kind::Crossfade
            | Kind::Compressor
            | Kind::NoiseGate
            | Kind::DcBlock
            | Kind::Scope
            | Kind::LineFilter
            | Kind::LineShape
            | Kind::LineSpectrum
    )
}
/// Room for the sides of a graph's boxes.
pub fn sides(g: &Graph) -> Vec<[f32; 2]> {
    if g.nodes.iter().any(|n| n.stereo) {
        vec![[0.0; 2]; g.nodes.len()]
    } else {
        vec![]
    }
}

/// Marks what is stereo in a finished graph.
pub fn spread(g: &mut Graph) {
    let may = |e: &Edge| {
        let to = g.nodes[e.to].module.kind;
        // Always was stereo, whatever the age of the file.
        let panned = g.nodes[e.from].module.kind == Kind::Pan && to == Kind::Out;
        let lands = match e.parameter {
            None => to == Kind::Out || processes(to),
            Some(Param::Operand) => matches!(to, Kind::Mix | Kind::Crossfade),
            Some(Param::InputC | Param::InputD) => to == Kind::Mix,
            _ => false,
        };
        (e.stereo || panned)
            && lands
            && e.output == Output::Main
            && if panned && !e.stereo {
                e.conversion == Conversion::Direct
            } else {
                !matches!(e.conversion, Conversion::Speech | Conversion::Media)
            }
    };
    let cables: Vec<bool> = g.edges.iter().map(may).collect();
    let marked = |start: Vec<bool>, forward: bool| {
        let mut found = start;
        loop {
            let mut grown = false;
            for (e, _) in g.edges.iter().zip(&cables).filter(|(_, may)| **may) {
                let (a, b) = if forward {
                    (e.from, e.to)
                } else {
                    (e.to, e.from)
                };
                if found[a] && !found[b] {
                    found[b] = true;
                    grown = true;
                }
            }
            if !grown {
                return found;
            }
        }
    };
    let sources: Vec<bool> = g.nodes.iter().map(|n| source(&n.module)).collect();
    let fed = marked(sources, true);
    let outs = g.nodes.iter().map(|n| n.module.kind == Kind::Out).collect();
    let heard = marked(outs, false);
    let stereo: Vec<bool> = g
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| fed[i] && heard[i] && n.module.kind != Kind::Out)
        .collect();
    for (e, may) in g.edges.iter_mut().zip(cables) {
        let to_out = g.nodes[e.to].module.kind == Kind::Out;
        e.stereo = may && stereo[e.from] && (to_out || stereo[e.to]);
    }
    for (n, stereo) in g.nodes.iter_mut().zip(stereo) {
        n.stereo = stereo;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        audio::Engine,
        media::Asset,
        model::{Drawing, Endpoint, Id, Project, INK},
        project,
    };

    const RATE: f32 = 48_000.0;

    /// Two seconds: 400 Hz left, 1 kHz right.
    fn file(channels: u16, name: &str) -> Asset {
        let mut bytes = std::io::Cursor::new(Vec::new());
        let spec = hound::WavSpec {
            channels,
            sample_rate: RATE as u32,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let mut wav = hound::WavWriter::new(&mut bytes, spec).unwrap();
        for i in 0..96_000 {
            let t = i as f32 / RATE * std::f32::consts::TAU;
            for c in 0..channels {
                let hz = if c == 0 { 400.0 } else { 1000.0 };
                wav.write_sample((t * hz).sin() * 0.5).unwrap();
            }
        }
        wav.finalize().unwrap();
        Asset::from_bytes(name.into(), "".into(), bytes.into_inner()).unwrap()
    }
    fn add(p: &mut Project, text: &str) -> Id {
        let drawing = Drawing::Rectangle {
            position: [0.0; 2],
            size: [100.0; 2],
            text: text.into(),
        };
        p.add(drawing, INK)
    }
    fn wire(p: &mut Project, from: Id, to: Id, parameter: Option<Param>) -> Id {
        let end = |id, parameter| Endpoint {
            position: [0.0; 2],
            attached: Some(id),
            output: Output::Main,
            parameter,
        };
        let drawing = Drawing::Arrow {
            from: end(from, None),
            to: end(to, parameter),
        };
        let id = p.add(drawing, INK);
        crate::graph::interpret_new_connection(p, id);
        id
    }
    /// A chain that starts with a file.
    fn chain(asset: Asset, labels: &[&str]) -> Project {
        let mut p = Project::empty();
        let ids: Vec<Id> = labels.iter().map(|l| add(&mut p, l)).collect();
        p.element_mut(ids[0]).unwrap().asset = Some(asset);
        for pair in ids.windows(2) {
            wire(&mut p, pair[0], pair[1], None);
        }
        p
    }
    /// How much of a frequency is in each side, after a second.
    fn heard(g: &Graph) -> [[f32; 2]; 2] {
        let mut engine = Engine::new(g, RATE);
        for _ in 0..24_000 {
            engine.sample_stereo(true, true);
        }
        let mut sums = [[[0.0f32; 2]; 2]; 2];
        for i in 0..24_000 {
            let frame = engine.sample_stereo(true, true);
            for (side, sums) in frame.iter().zip(&mut sums) {
                for (hz, sum) in [400.0, 1000.0].iter().zip(sums) {
                    let t = i as f32 / RATE * std::f32::consts::TAU * hz;
                    sum[0] += side * t.sin() / 12_000.0;
                    sum[1] += side * t.cos() / 12_000.0;
                }
            }
        }
        sums.map(|side| side.map(|s| s[0].hypot(s[1])))
    }
    /// Left hears only its frequency and right only its own.
    fn apart(g: &Graph) -> bool {
        let [left, right] = heard(g);
        left[0] > 0.01 && right[1] > 0.01 && left[1] < left[0] * 0.1 && right[0] < right[1] * 0.1
    }

    #[test]
    fn stereo_files_play_in_stereo() {
        for name in ["two.wav", "two"] {
            let g = Graph::from_project(&chain(file(2, name), &["AUDIO FILE", "OUT"]));
            assert!(g.warnings.is_empty(), "{:?}", g.warnings);
            assert!(g.nodes[0].stereo && g.edges[0].stereo);
            let [left, right] = heard(&g);
            assert!((left[0] - 0.5).abs() < 0.01 && (right[1] - 0.5).abs() < 0.01);
            assert!(left[1] < 0.001 && right[0] < 0.001);
        }
    }
    #[test]
    fn files_that_are_mono_stay_mono() {
        for channels in [1, 3] {
            let p = chain(file(channels, "a.wav"), &["AUDIO FILE", "CHORUS", "OUT"]);
            let g = Graph::from_project(&p);
            assert!(g.nodes.iter().all(|n| !n.stereo) && g.edges.iter().all(|e| !e.stereo));
            assert!(sides(&g).is_empty());
        }
    }
    #[test]
    fn instruments_and_effects_keep_the_sides_apart() {
        for label in [
            "REVERB",
            "DELAY\nTIME 10 ms",
            "CHORUS",
            "FLANGER",
            "PHASER",
            "LPF\n8 kHz",
            "LPF\n8 kHz\nMODEL LADDER",
            "DRIVE",
            "COMPRESSOR",
            "TREMOLO",
            "GAIN\nGAIN 0.5",
            "MIX",
            "VCA",
            "SCOPE",
        ] {
            let p = chain(file(2, "a.wav"), &["AUDIO FILE", label, "OUT"]);
            let g = Graph::from_project(&p);
            assert!(g.edges.iter().all(|e| e.stereo), "{label}");
            assert!(apart(&g), "{label}: {:?}", heard(&g));
        }
        for label in ["SAMPLER\nLOOP 1", "GRANULAR\nDENSITY 20"] {
            for rest in [&["OUT"][..], &["REVERB", "OUT"]] {
                let labels = [&[label], rest].concat();
                let g = Graph::from_project(&chain(file(2, "a.wav"), &labels));
                assert!(apart(&g), "{labels:?}: {:?}", heard(&g));
            }
        }
    }
    #[test]
    fn the_sides_meet_where_a_box_is_mono() {
        // OSC is no processor: what modulates it is the middle.
        let mut p = chain(file(2, "a.wav"), &["AUDIO FILE", "GAIN", "OUT"]);
        let osc = add(&mut p, "OSC\n300 Hz");
        let gain = p.elements[1].id;
        let control = wire(&mut p, gain, osc, Some(Param::Frequency));
        let out = p.elements[2].id;
        wire(&mut p, osc, out, None);
        let g = Graph::from_project(&p);
        let edge = g.edges.iter().find(|e| e.id == control).unwrap();
        assert!(!edge.stereo);
        assert!(!g.nodes.iter().find(|n| n.id == osc).unwrap().stereo);
        // And what doesn't lead to an OUT isn't worked out twice.
        let mut p = chain(file(2, "a.wav"), &["AUDIO FILE", "OUT"]);
        let file = p.elements[0].id;
        let reverb = add(&mut p, "REVERB");
        wire(&mut p, file, reverb, None);
        let g = Graph::from_project(&p);
        assert!(!g.nodes.iter().find(|n| n.id == reverb).unwrap().stereo);
    }
    #[test]
    fn mixers_take_stereo_at_their_other_inputs() {
        for (label, param) in [
            ("MIX", Param::Operand),
            ("MIX", Param::InputC),
            ("MIX", Param::InputD),
            ("CROSSFADE\nMIX 1", Param::Operand),
        ] {
            let mut p = chain(file(2, "a.wav"), &["AUDIO FILE"]);
            let file = p.elements[0].id;
            let mix = add(&mut p, label);
            let out = add(&mut p, "OUT");
            wire(&mut p, file, mix, Some(param));
            wire(&mut p, mix, out, None);
            assert!(apart(&Graph::from_project(&p)), "{label} {param:?}");
        }
    }
    /// As they come from a file of before: no cable is allowed to carry both sides.
    #[test]
    fn older_cables_carry_the_middle_and_panned_outs_stay_stereo() {
        let mut p = chain(file(2, "a.wav"), &["AUDIO FILE", "CHORUS", "OUT"]);
        for e in &mut p.elements {
            e.stereo = false;
        }
        let text = serde_json::to_string(&p).unwrap();
        assert!(!text.contains("\"stereo\""));
        let p = project::decode(&text).unwrap();
        let g = Graph::from_project(&p);
        assert!(g.nodes.iter().all(|n| !n.stereo) && sides(&g).is_empty());
        let mut engine = Engine::new(&g, RATE);
        for _ in 0..4800 {
            let [left, right] = engine.sample_stereo(true, false);
            assert_eq!(left, right);
        }
        let mut p = Project::empty();
        let ids = ["OSC", "PAN\nPAN 1", "OUT"].map(|l| add(&mut p, l));
        wire(&mut p, ids[0], ids[1], None);
        wire(&mut p, ids[1], ids[2], None);
        for e in &mut p.elements {
            e.stereo = false;
        }
        let g = Graph::from_project(&p);
        assert!(g.edges.iter().any(|e| e.stereo));
    }
    #[test]
    fn new_cables_are_saved_as_stereo_and_can_be_made_mono() {
        let mut p = chain(file(2, "a.wav"), &["AUDIO FILE", "CHORUS", "OUT"]);
        let saved = serde_json::to_string(&p).unwrap();
        let g = Graph::from_project(&p);
        assert_eq!(Graph::from_project(&project::decode(&saved).unwrap()), g);
        let last = p.elements.last().unwrap().id;
        p.element_mut(last).unwrap().stereo = false;
        let g = Graph::from_project(&p);
        assert!(g.nodes.iter().all(|n| !n.stereo));
    }
    /// A loop with no stereo source in it is mono, and one with a source is stable.
    #[test]
    fn feedback_has_sides_only_if_something_gives_it_some() {
        let mut p = Project::empty();
        let ids = ["OSC", "DELAY", "OUT"].map(|l| add(&mut p, l));
        wire(&mut p, ids[0], ids[1], None);
        let back = wire(&mut p, ids[1], ids[1], None);
        p.element_mut(back).unwrap().amount = 0.5;
        wire(&mut p, ids[1], ids[2], None);
        assert!(Graph::from_project(&p).edges.iter().all(|e| !e.stereo));
        let mut p = chain(file(2, "a.wav"), &["AUDIO FILE", "DELAY", "OUT"]);
        let delay = p.elements[1].id;
        let back = wire(&mut p, delay, delay, None);
        p.element_mut(back).unwrap().amount = 0.5;
        let g = Graph::from_project(&p);
        assert!(g.edges.iter().any(|e| e.stereo && e.feedback));
        assert!(apart(&g), "{:?}", heard(&g));
    }
    /// What isn't stereo is computed as without any stereo in the sketch.
    #[test]
    fn mono_parts_of_a_stereo_sketch_sound_the_same() {
        let labels = ["SAW\nAMP 0.2", "LPF", "REVERB", "CHORUS", "OUT"];
        let mut p = chain(file(2, "a.wav"), &["AUDIO FILE\nGAIN 0", "OUT"]);
        let ids = labels.map(|l| add(&mut p, l));
        for pair in ids.windows(2) {
            wire(&mut p, pair[0], pair[1], None);
        }
        let mixed = Graph::from_project(&p);
        assert!(mixed.nodes[0].stereo && mixed.nodes.iter().filter(|n| n.stereo).count() == 1);
        for e in p.elements.iter_mut().filter(|e| e.asset.is_some()) {
            e.asset = None;
            *e.text_mut().unwrap() = "DC\nVALUE 0".into();
        }
        let mono = Graph::from_project(&p);
        let (mut a, mut b) = (Engine::new(&mixed, RATE), Engine::new(&mono, RATE));
        for _ in 0..9600 {
            let (a, b) = (a.sample_stereo(true, false), b.sample_stereo(true, false));
            assert_eq!(a[0].to_bits(), a[1].to_bits());
            assert_eq!(a[0], b[0]);
        }
    }
    #[test]
    fn a_path_becomes_stereo_while_it_plays() {
        let mut p = chain(file(2, "a.wav"), &["AUDIO FILE", "REVERB", "OUT"]);
        let stereo = Graph::from_project(&p);
        for e in &mut p.elements {
            e.stereo = false;
        }
        let mono = Graph::from_project(&p);
        let mut engine = Engine::new(&mono, RATE);
        for graph in [&stereo, &mono, &stereo, &stereo] {
            for _ in 0..4800 {
                let [l, r] = engine.sample_stereo(true, false);
                assert!(l.is_finite() && r.is_finite() && l.abs() <= 1.5 && r.abs() <= 1.5);
            }
            let mut next = Engine::new(graph, RATE);
            next.inherit(&mut engine);
            engine = next;
        }
        let mut fresh = Engine::new(&stereo, RATE);
        engine.restart();
        for _ in 0..4800 {
            assert_eq!(
                engine.sample_stereo(true, false),
                fresh.sample_stereo(true, false)
            );
        }
    }
}

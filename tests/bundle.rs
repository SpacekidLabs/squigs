//! A `.squigs` file is a bundle: it holds the imported files themselves.
use squigs::{
    audio::Engine,
    graph::{interpret_new_connection, Graph},
    media::Asset,
    model::{Drawing, Endpoint, Project, INK},
    parser::Output,
    project,
};

fn render(p: &Project) -> Vec<[f32; 2]> {
    let mut engine = Engine::new(&Graph::from_project(p), 48_000.0);
    (0..24_000)
        .map(|_| engine.sample_stereo(true, false))
        .collect()
}

#[test]
fn a_sketch_opens_and_sounds_the_same_without_its_original_files() {
    let dir = std::env::temp_dir().join(format!("squigs-bundle-{}", std::process::id()));
    let originals = dir.join("originals");
    std::fs::create_dir_all(&originals).unwrap();
    let wav = originals.join("pluck.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(&wav, spec).unwrap();
    for i in 0..22_050 {
        let x = (i as f32 * 0.05).sin() * (-i as f32 / 6000.0).exp();
        writer.write_sample((x * 20_000.0) as i16).unwrap();
    }
    writer.finalize().unwrap();

    let mut p = Project::empty();
    let mut ids = vec![];
    for (text, asset) in [
        ("SAMPLER\nLOOP 1", true),
        ("GRANULAR", true),
        ("OUT", false),
    ] {
        let id = p.add(
            Drawing::Rectangle {
                position: [0.0; 2],
                size: [100.0; 2],
                text: text.into(),
            },
            INK,
        );
        if asset {
            p.element_mut(id).unwrap().asset = Some(Asset::read(&wav).unwrap());
        }
        ids.push(id);
    }
    for from in [ids[0], ids[1]] {
        let end = |id| Endpoint {
            position: [0.0; 2],
            attached: Some(id),
            output: Output::Main,
            parameter: None,
        };
        let wire = p.add(
            Drawing::Arrow {
                from: end(from),
                to: end(ids[2]),
            },
            INK,
        );
        interpret_new_connection(&mut p, wire);
    }
    let before = render(&p);
    assert!(before.iter().any(|f| f[0].abs() > 0.05), "silent");
    let sketch = dir.join("sketch.squigs");
    project::save(&sketch, &p).unwrap();

    // Another machine: only the one file, under another path.
    std::fs::remove_dir_all(&originals).unwrap();
    let moved = dir.join("moved.squigs");
    std::fs::rename(&sketch, &moved).unwrap();
    let opened = project::load(&moved).unwrap();
    assert_eq!(opened, p);
    assert_eq!(render(&opened), before);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn plain_sketches_still_open_and_save() {
    let dir = std::env::temp_dir().join(format!("squigs-plain-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for board in [Project::default(), Project::sequencing_board()] {
        let path = dir.join("plain.squigs");
        project::save(&path, &board).unwrap();
        assert!(std::fs::metadata(&path).unwrap().len() < 100_000);
        assert_eq!(project::load(&path).unwrap(), board);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

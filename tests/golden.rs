//! Old sketches keep sounding the same. Every OUT box of every example and built-in
//! board is measured before the output stage, in blocks of a quarter second, and
//! compared with `golden.txt`. After an intended change of sound, rewrite it with
//! `SQUIGS_GOLDEN=write cargo test --test golden` and say so in the changelog.
use squigs::{audio::Engine, graph::Graph, model::Project, parser::Kind, project};
use std::{collections::BTreeMap, fmt::Write, path::Path};

const RATE: usize = 48_000;
const BLOCK: usize = RATE / 4;

fn sketches() -> Vec<(String, Project)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    // `saved` holds files written by older versions.
    let mut all: Vec<_> = ["examples", "tests/saved"]
        .iter()
        .flat_map(|dir| std::fs::read_dir(root.join(dir)).unwrap())
        .map(|entry| entry.unwrap().path())
        .filter(|path| project::is_sketch(path))
        .map(|path| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name, project::load(&path).unwrap())
        })
        .collect();
    all.sort_by(|a, b| a.0.cmp(&b.0));
    for (name, project) in [
        ("board:starter", Project::default()),
        ("board:planning", Project::planning_board()),
        ("board:sequencing", Project::sequencing_board()),
        ("board:instruments", Project::instrument_board()),
        ("board:samples", squigs::sampler::demo_project()),
        ("board:resonators", squigs::resonator::demo_project()),
        ("board:live-media", squigs::live_media::demo_project()),
    ] {
        all.push((name.into(), project));
    }
    all
}

/// `name/out id` to the level of each block.
fn measure(name: &str, project: &Project, levels: &mut BTreeMap<String, Vec<f32>>) {
    let graph = Graph::from_project(project);
    // The system voice differs between macOS versions.
    if graph
        .nodes
        .iter()
        .any(|n| n.module.kind == Kind::Tts && !n.module.speech.is_empty())
    {
        return;
    }
    let outs: Vec<_> = graph
        .nodes
        .iter()
        .filter(|n| n.module.kind == Kind::Out)
        .map(|n| n.id)
        .collect();
    let mut engine = Engine::new(&graph, RATE as f32);
    for block in 0..8 {
        let mut sums = vec![0.0f64; outs.len()];
        for _ in 0..BLOCK {
            engine.sample_stereo(true, block % 2 == 0);
            for (sum, id) in sums.iter_mut().zip(&outs) {
                *sum += (engine.value(*id).unwrap() as f64).powi(2);
            }
        }
        for (sum, id) in sums.iter().zip(&outs) {
            levels
                .entry(format!("{name}/{id}"))
                .or_default()
                .push((sum / BLOCK as f64).sqrt() as f32);
        }
    }
}

#[test]
fn old_sketches_sound_the_same() {
    let mut levels = BTreeMap::new();
    for (name, project) in sketches() {
        measure(&name, &project, &mut levels);
    }
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden.txt");
    if std::env::var("SQUIGS_GOLDEN").is_ok_and(|v| v == "write") {
        let mut text = String::new();
        for (name, blocks) in &levels {
            let blocks: Vec<_> = blocks.iter().map(|v| format!("{v:.6}")).collect();
            writeln!(text, "{name}\t{}", blocks.join(" ")).unwrap();
        }
        std::fs::write(file, text).unwrap();
        return;
    }
    let golden = std::fs::read_to_string(file).unwrap();
    assert!(golden.lines().count() > 10);
    for line in golden.lines() {
        let (name, blocks) = line.split_once('\t').unwrap();
        let now = levels.get(name).unwrap_or_else(|| panic!("{name} is gone"));
        for (i, (then, now)) in blocks.split(' ').zip(now).enumerate() {
            let then: f32 = then.parse().unwrap();
            assert!(
                (then - now).abs() <= then * 0.02 + 2e-5,
                "{name} block {i}: was {then}, is {now}"
            );
        }
    }
}

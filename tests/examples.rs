//! Every sketch in `examples/` loads and renders a second of audio.
use squigs::{audio::Engine, graph::Graph, project};
use std::path::{Path, PathBuf};

const RATE: usize = 48_000;

fn sketches() -> Vec<PathBuf> {
    let mut paths: Vec<_> =
        std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("examples"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| project::is_sketch(path))
            .collect();
    paths.sort();
    paths
}

/// Loads a sketch, renders one second with the gate held, and returns the loudest sample.
fn render(path: &Path) -> f32 {
    let name = path.display();
    let project = project::load(path).unwrap_or_else(|e| panic!("{name}: {e}"));
    let mut graph = Graph::from_project(&project);
    graph
        .prepare_speech()
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    let mut engine = Engine::new(&graph, RATE as f32);
    let mut peak = 0.0f32;
    for i in 0..RATE {
        for sample in engine.sample_stereo(true, true) {
            assert!(sample.is_finite(), "{name}: not finite at frame {i}");
            peak = peak.max(sample.abs());
        }
    }
    peak
}

#[test]
fn every_example_renders_a_second_of_audio() {
    let paths = sketches();
    assert!(!paths.is_empty(), "no sketches in examples/");
    for path in paths {
        let peak = render(&path);
        assert!(peak > 0.001, "{}: silent", path.display());
        assert!(peak <= 1.0, "{}: peak {peak}", path.display());
    }
}

#[test]
fn a_legacy_exaclibre_example_renders_too() {
    let dir = std::env::temp_dir().join(format!("squigs-examples-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let legacy = dir.join("starter.exaclibre");
    let starter = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/starter.squigs");
    std::fs::copy(starter, &legacy).unwrap();
    let peak = render(&legacy);
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(peak > 0.001, "silent");
}

/// `tests/saved` holds files written by older versions. Opening one changes nothing in
/// it, so it isn't marked as edited and an older version can still open what is saved.
#[test]
fn files_of_older_versions_open_unchanged() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/saved");
    let mut count = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let mut project = project::load(&path).unwrap();
        project.update_frames();
        project.update_lines();
        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(
            serde_json::to_string_pretty(&project).unwrap() == saved,
            "{} has changed",
            path.display()
        );
        assert!(Graph::from_project(&project).warnings.is_empty());
        count += 1;
    }
    assert!(count > 0);
}

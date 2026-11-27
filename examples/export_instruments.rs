fn main() {
    let project = exaclibre::model::Project::instrument_board();
    exaclibre::project::save(
        std::path::Path::new("examples/keys-notes-stereo.exaclibre"),
        &project,
    )
    .unwrap();
    exaclibre::audio::render_wav(
        std::path::Path::new("artifacts/keys-notes-stereo.wav"),
        &exaclibre::graph::Graph::from_project(&project),
        8.0,
    )
    .unwrap();
}

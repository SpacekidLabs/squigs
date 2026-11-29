fn main() {
    let project = squigs::model::Project::instrument_board();
    squigs::project::save(
        std::path::Path::new("examples/keys-notes-stereo.squigs"),
        &project,
    )
    .unwrap();
    squigs::audio::render_wav(
        std::path::Path::new("artifacts/keys-notes-stereo.wav"),
        &squigs::graph::Graph::from_project(&project),
        8.0,
    )
    .unwrap();
}

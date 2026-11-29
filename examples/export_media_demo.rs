fn main() {
    let project = squigs::model::Project::media_board();
    squigs::project::save(
        std::path::Path::new("examples/anything-into-sound.squigs"),
        &project,
    )
    .unwrap();
    squigs::audio::render_wav(
        std::path::Path::new("artifacts/speech-demo.wav"),
        &squigs::graph::Graph::from_project(&project),
        6.0,
    )
    .unwrap();
}

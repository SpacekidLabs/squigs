fn main() {
    let project = exaclibre::model::Project::media_board();
    exaclibre::project::save(
        std::path::Path::new("examples/anything-into-sound.exaclibre"),
        &project,
    )
    .unwrap();
    exaclibre::audio::render_wav(
        std::path::Path::new("artifacts/speech-demo.wav"),
        &exaclibre::graph::Graph::from_project(&project),
        6.0,
    )
    .unwrap();
}

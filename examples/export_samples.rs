fn main() {
    let project = exaclibre::sampler::demo_project();
    exaclibre::project::save(
        std::path::Path::new("examples/samples-and-grains.exaclibre"),
        &project,
    )
    .unwrap();
    exaclibre::audio::render_wav(
        std::path::Path::new("artifacts/samples-and-grains.wav"),
        &exaclibre::graph::Graph::from_project(&project),
        6.0,
    )
    .unwrap();
}

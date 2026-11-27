fn main() {
    let project = exaclibre::resonator::demo_project();
    exaclibre::project::save(
        std::path::Path::new("examples/imaginary-materials.exaclibre"),
        &project,
    )
    .unwrap();
    exaclibre::audio::render_wav(
        std::path::Path::new("artifacts/imaginary-materials.wav"),
        &exaclibre::graph::Graph::from_project(&project),
        6.0,
    )
    .unwrap();
}

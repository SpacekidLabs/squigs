fn main() {
    let project = squigs::resonator::demo_project();
    squigs::project::save(
        std::path::Path::new("examples/imaginary-materials.squigs"),
        &project,
    )
    .unwrap();
    squigs::audio::render_wav(
        std::path::Path::new("artifacts/imaginary-materials.wav"),
        &squigs::graph::Graph::from_project(&project),
        6.0,
    )
    .unwrap();
}

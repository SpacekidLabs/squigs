fn main() {
    let project = squigs::sampler::demo_project();
    squigs::project::save(
        std::path::Path::new("examples/samples-and-grains.squigs"),
        &project,
    )
    .unwrap();
    squigs::audio::render_wav(
        std::path::Path::new("artifacts/samples-and-grains.wav"),
        &squigs::graph::Graph::from_project(&project),
        6.0,
    )
    .unwrap();
}

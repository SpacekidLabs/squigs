fn main() {
    let project = squigs::live_media::demo_project();
    squigs::project::save(
        std::path::Path::new("examples/pictures-words-feedback.squigs"),
        &project,
    )
    .unwrap();
    squigs::audio::render_wav(
        std::path::Path::new("artifacts/pictures-words-feedback.wav"),
        &squigs::graph::Graph::from_project(&project),
        6.0,
    )
    .unwrap();
    let graph = squigs::graph::Graph::from_project(&project);
    let mut engine = squigs::audio::Engine::new(&graph, 44100.0);
    for _ in 0..88200 {
        engine.sample(true, false);
    }
    for node in &graph.nodes {
        if !squigs::live_media::is_live(node.module.kind) {
            continue;
        }
        let frame = engine.media_frame(node.id).unwrap();
        if frame.image {
            let mut picture = image::RgbImage::new(frame.width as u32, frame.height as u32);
            for (i, pixel) in picture.pixels_mut().enumerate() {
                *pixel = image::Rgb(squigs::live_media::rgb(frame.cells[i]));
            }
            picture
                .save(format!("artifacts/live-medium-{}.png", node.id))
                .unwrap();
        } else {
            std::fs::write(
                format!("artifacts/live-medium-{}.txt", node.id),
                frame.text(),
            )
            .unwrap();
        }
    }
}

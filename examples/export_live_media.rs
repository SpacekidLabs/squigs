fn main() {
    let project = exaclibre::live_media::demo_project();
    exaclibre::project::save(
        std::path::Path::new("examples/pictures-words-feedback.exaclibre"),
        &project,
    )
    .unwrap();
    exaclibre::audio::render_wav(
        std::path::Path::new("artifacts/pictures-words-feedback.wav"),
        &exaclibre::graph::Graph::from_project(&project),
        6.0,
    )
    .unwrap();
    let graph = exaclibre::graph::Graph::from_project(&project);
    let mut engine = exaclibre::audio::Engine::new(&graph, 44100.0);
    for _ in 0..88200 {
        engine.sample(true, false);
    }
    for node in &graph.nodes {
        if !exaclibre::live_media::is_live(node.module.kind) {
            continue;
        }
        let frame = engine.media_frame(node.id).unwrap();
        if frame.image {
            let mut picture = image::RgbImage::new(frame.width as u32, frame.height as u32);
            for (i, pixel) in picture.pixels_mut().enumerate() {
                *pixel = image::Rgb(exaclibre::live_media::rgb(frame.cells[i]));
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

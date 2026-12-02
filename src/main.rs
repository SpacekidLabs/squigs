#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod editor;
mod open_files;

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--render") {
        let path = args.get(2).map(String::as_str).unwrap_or("sketch.wav");
        let project = if let Some(path) = args.get(3) {
            squigs::project::load(std::path::Path::new(path)).unwrap_or_else(|e| {
                eprintln!("{e}");
                std::process::exit(1)
            })
        } else {
            squigs::model::Project::default()
        };
        if let Err(e) = squigs::audio::render_wav(
            std::path::Path::new(path),
            &squigs::graph::Graph::from_project(&project),
            4.0,
        ) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        println!("Rendered 4 seconds to {path}");
        return Ok(());
    }
    open_files::install();
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_inner_size([1280.0, 860.0])
        .with_min_inner_size([760.0, 560.0])
        .with_title("Squigs")
        .with_icon(
            eframe::icon_data::from_png_bytes(include_bytes!("../assets/Squigs.png"))
                .expect("bundled Squigs icon"),
        );
    if cfg!(target_os = "macos") {
        // Keep AppKit's window controls, resizing, and full-screen behavior.
        viewport = viewport
            .with_fullsize_content_view(true)
            .with_title_shown(false)
            .with_titlebar_shown(false)
            .with_titlebar_buttons_shown(true);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Squigs",
        options,
        Box::new(move |cc| {
            let mut editor = editor::Editor::new(cc);
            if args.get(1).map(String::as_str) == Some("--open") {
                if let Some(path) = args.get(2) {
                    editor
                        .open_initial(std::path::Path::new(path))
                        .map_err(std::io::Error::other)?;
                }
            }
            Ok(Box::new(editor))
        }),
    )
}

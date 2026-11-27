fn main() {
    exaclibre::project::save(
        std::path::Path::new("examples/starter.exaclibre"),
        &exaclibre::model::Project::default(),
    )
    .expect("save starter project");
    exaclibre::project::save(
        std::path::Path::new("examples/sound-sketches.exaclibre"),
        &exaclibre::model::Project::planning_board(),
    )
    .expect("save planning board");
    exaclibre::project::save(
        std::path::Path::new("examples/sequencing.exaclibre"),
        &exaclibre::model::Project::sequencing_board(),
    )
    .expect("save sequencing board");
}

fn main() {
    squigs::project::save(
        std::path::Path::new("examples/starter.squigs"),
        &squigs::model::Project::default(),
    )
    .expect("save starter project");
    squigs::project::save(
        std::path::Path::new("examples/sound-sketches.squigs"),
        &squigs::model::Project::planning_board(),
    )
    .expect("save planning board");
    squigs::project::save(
        std::path::Path::new("examples/sequencing.squigs"),
        &squigs::model::Project::sequencing_board(),
    )
    .expect("save sequencing board");
}

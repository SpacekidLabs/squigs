fn main() {
    std::fs::write("CHEATSHEET.md", exaclibre::catalog::markdown()).expect("write cheatsheet");
}

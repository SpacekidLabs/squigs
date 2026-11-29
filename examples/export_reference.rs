fn main() {
    std::fs::write("CHEATSHEET.md", squigs::catalog::markdown()).expect("write cheatsheet");
}

#[test]
fn reads_individual_files() {
    let _ = std::fs::read_to_string((std::path::Path::new("fixtures")).join("cat/case/data.txt")).unwrap();
    let _ = std::fs::read_to_string("test-cases/codebase-analysis/demo/fixture/data.txt").unwrap();
}

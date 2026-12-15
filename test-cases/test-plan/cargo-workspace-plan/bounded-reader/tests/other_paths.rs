fn fixture(name: &str) -> &str { name }

mod saved_fixture {
    pub fn materialize(_: &str, _: &str) {}
}

#[test]
fn unknown_inputs() {
    let name = "fixtures";
    let root = std::path::PathBuf::from(name);
    let _ = root.join("input.txt");
    let _ = std::path::Path::new(name).join("case");
    let _ = std::path::Path::new("category").join("fixtures");
    let _ = fixture(name);
    saved_fixture::materialize(name, "data");
    let _ = std::fs::read_to_string(name);
    let _ = std::fs::read("data.json");
}

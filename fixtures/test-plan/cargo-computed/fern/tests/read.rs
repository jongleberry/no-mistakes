#[test]
fn reads() {
    let name = std::env::var("INPUT").unwrap_or_else(|_| "input.json".into());
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(name);
    assert_eq!(std::fs::read_to_string(path).unwrap().trim(), "7");
}

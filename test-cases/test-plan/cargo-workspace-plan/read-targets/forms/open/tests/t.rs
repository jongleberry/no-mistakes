use std::fs::File;
use std::io::Read;
use std::path::PathBuf;

#[test]
fn guard() {
    let mut text = String::new();
    let mut file = File::open(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../core/src/price.rs")).unwrap();
    file.read_to_string(&mut text).unwrap();
    assert!(text.contains("total"));
}

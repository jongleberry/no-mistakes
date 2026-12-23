use std::path::Path;

#[test]
fn guard() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../core/src");
    for name in ["price.rs"] {
        std::fs::read_to_string(root.join(name)).unwrap();
    }
}

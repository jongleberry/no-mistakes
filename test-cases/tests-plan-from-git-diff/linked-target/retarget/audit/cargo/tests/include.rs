#[test]
fn reads() {
    let _ = include_dir::include_dir!("$CARGO_MANIFEST_DIR/alias");
}

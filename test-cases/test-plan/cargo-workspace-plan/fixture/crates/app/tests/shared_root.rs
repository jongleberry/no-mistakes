#[test]
fn reads_shared_root() {
    let _ =
        std::fs::read_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/"))
            .unwrap();
}

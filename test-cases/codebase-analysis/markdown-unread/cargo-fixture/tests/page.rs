const PAGE: &[u8] = include_bytes!("../docs/broken.md");

#[test]
fn the_page_has_text() {
    assert!(!PAGE.is_empty());
}

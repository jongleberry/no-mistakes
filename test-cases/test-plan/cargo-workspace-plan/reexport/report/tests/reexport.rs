#[test]
fn reexports() {
    assert_eq!(report::parse_text("ab"), 4);
}

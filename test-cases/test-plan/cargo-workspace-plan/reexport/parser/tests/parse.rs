use parser::parse;

#[test]
fn doubles() {
    assert_eq!(parse("ab"), 4);
}

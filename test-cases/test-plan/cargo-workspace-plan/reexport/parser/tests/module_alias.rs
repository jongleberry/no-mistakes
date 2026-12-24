use parser::current::parse;

#[test]
fn doubles() {
    assert_eq!(parse("ab"), 4);
}

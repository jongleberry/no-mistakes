use parser::{indent, tabulate};

#[test]
fn whitespace() {
    assert_eq!(indent(), 4);
    assert_eq!(tabulate(), '\t');
}

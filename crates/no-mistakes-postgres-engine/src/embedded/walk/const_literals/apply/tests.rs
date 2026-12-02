use super::super::{LiteralObjects, Splice};
use super::rewrite;

#[test]
fn a_user_nul_is_not_a_splice_sentinel() {
    let objects = LiteralObjects::default();
    let sql = "SELECT '\0' FROM orders\nOFFSET 1";
    assert!(rewrite(&objects, sql, &[]).is_none());
}

#[test]
fn a_poisoned_sentinel_keeps_the_surrounding_sql() {
    let mut objects = LiteralObjects::default();
    objects.poisoned.insert("SQL".into());
    objects.literals.borrow_mut().push(Splice {
        name: "SQL".into(),
        literal: "orders".into(),
        placeholder: 1,
    });
    let outcome =
        rewrite(&objects, "SELECT id FROM \x000\x00 OFFSET 10", &[]).expect("poisoned splice");
    assert!(outcome.poisoned);
    assert_eq!(outcome.sql, "SELECT id FROM sql_placeholder_1 OFFSET 10");
    assert_eq!(outcome.placeholders, [(1, 16)]);
    assert!(rewrite(&objects, "SELECT '\0' OFFSET 10", &[]).is_none());
}

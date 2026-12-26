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
    assert_eq!(outcome.poisoned_position, Some((1, 16)));
    assert_eq!(outcome.sql, "SELECT id FROM sql_placeholder_1 OFFSET 10");
    assert_eq!(outcome.placeholders, [(1, 16)]);
    assert!(rewrite(&objects, "SELECT '\0' OFFSET 10", &[]).is_none());
}

#[test]
fn poisoned_splice_preserves_earlier_pinned_positions() {
    use super::apply_optional;
    use crate::embedded::source_positions::pinned;

    let mut objects = LiteralObjects::default();
    objects.poisoned.insert("POISONED".into());
    objects.literals.borrow_mut().push(Splice {
        name: "POISONED".into(),
        literal: "rooms".into(),
        placeholder: 1,
    });
    let mut poisoned_sql = Some("SELECT id\nFROM \x000\x00\nOFFSET 5".to_string());
    let mut poisoned_positions = pinned("SELECT id\nFROM \x000\x00\nOFFSET 5", 10, None);
    let mut poisoned_placeholders = Vec::new();
    let poisoned = apply_optional(
        &objects,
        &mut poisoned_sql,
        &mut poisoned_positions,
        &mut poisoned_placeholders,
        10,
    );
    assert_eq!(poisoned, Some((2, 6)));
    assert_eq!(
        poisoned_sql.as_deref(),
        Some("SELECT id\nFROM sql_placeholder_1\nOFFSET 5")
    );
    assert_eq!(
        poisoned_positions
            .iter()
            .map(|p| (p.sql_line, p.source_line))
            .collect::<Vec<_>>(),
        [(1, 10), (2, 10), (3, 10)]
    );

    let clean_objects = LiteralObjects::default();
    clean_objects.literals.borrow_mut().push(Splice {
        name: "CLEAN".into(),
        literal: "rooms".into(),
        placeholder: 1,
    });
    let mut clean_sql = Some("SELECT id\nFROM \x000\x00\nORDER BY id".to_string());
    let mut clean_positions = pinned("SELECT id\nFROM \x000\x00\nORDER BY id", 10, None);
    let mut clean_placeholders = Vec::new();
    let clean_poisoned = apply_optional(
        &clean_objects,
        &mut clean_sql,
        &mut clean_positions,
        &mut clean_placeholders,
        10,
    );
    assert_eq!(clean_poisoned, None);
    assert_eq!(
        clean_positions
            .iter()
            .map(|p| (p.sql_line, p.source_line))
            .collect::<Vec<_>>(),
        [(1, 10), (2, 10), (3, 10)]
    );
}

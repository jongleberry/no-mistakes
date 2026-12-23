//! Targets no statement parses to, which must never read as a stable part.
use super::target_part;
use crate::statement_facts::SqlValueForm;
use sqlparser::ast::{Ident, ObjectNamePart};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::{Location, Span, Tokenizer};

fn part(sql: &str) -> Option<Vec<SqlValueForm>> {
    let tokens = Tokenizer::new(&PostgreSqlDialect {}, sql)
        .tokenize_with_location()
        .unwrap();
    let span = Span::new(Location::new(1, 1), Location::new(1, 2));
    let name = ObjectNamePart::Identifier(Ident::with_span(span, "a"));
    target_part(Some(&name), &tokens, None)
}

#[test]
fn unreadable_targets_are_unknown() {
    let unknown = Some(vec![SqlValueForm::Other]);
    assert_eq!(target_part(None, &[], None), unknown);
    for sql in ["b = 1", "a b = 1", "a[1 = 2", "a[) = 2", "a[1 2] = 3"] {
        assert_eq!(part(sql), unknown, "{sql}");
    }
}

#[test]
fn brackets_inside_a_subscript_do_not_split_it() {
    assert_eq!(part("a = 1"), None);
    assert_eq!(part("a.b = 1"), Some(Vec::new()));
    assert_eq!(part("a[(1)][b[2]] = 1").unwrap().len(), 2);
}

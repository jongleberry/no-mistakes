//! Targets no statement parses to, which must never read as a stable part.
use super::{target_part, TargetNames};
use crate::statement_facts::SqlSubscriptRead;
use sqlparser::ast::{Ident, ObjectNamePart, Statement};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Location, Span, Tokenizer};

fn part(sql: &str) -> Option<Vec<SqlSubscriptRead>> {
    let tokens = Tokenizer::new(&PostgreSqlDialect {}, sql)
        .tokenize_with_location()
        .unwrap();
    let span = Span::new(Location::new(1, 1), Location::new(1, 2));
    let name = ObjectNamePart::Identifier(Ident::with_span(span, "a"));
    target_part(Some(&name), &tokens, None, &names())
}

fn names() -> TargetNames {
    let statement = Parser::parse_sql(&PostgreSqlDialect {}, "INSERT INTO t VALUES (1)")
        .unwrap()
        .remove(0);
    let Statement::Insert(insert) = statement else {
        unreachable!("an INSERT");
    };
    TargetNames::of(&insert, false)
}

#[test]
fn unreadable_targets_are_unknown() {
    let unknown = Some(vec![SqlSubscriptRead::Unproven { text: None }]);
    assert_eq!(target_part(None, &[], None, &names()), unknown);
    for sql in ["b = 1", "a b = 1", "a[1 = 2", "a[) = 2"] {
        assert_eq!(part(sql), unknown, "{sql}");
    }
    let bound = SqlSubscriptRead::Unproven {
        text: Some("1 2".to_string()),
    };
    assert_eq!(part("a[1 2] = 3"), Some(vec![bound]));
}

#[test]
fn brackets_inside_a_subscript_do_not_split_it() {
    assert_eq!(part("a = 1"), None);
    assert_eq!(part("a.b = 1"), Some(Vec::new()));
    // The constant index reads nothing; `b[2]` reads the column `b`.
    assert_eq!(part("a[(1)][b[2]] = 1").unwrap().len(), 1);
}

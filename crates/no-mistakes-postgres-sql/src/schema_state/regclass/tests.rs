use super::{literal_reference, reference, Reference};
use crate::parse::parse_postgres_expression;
use crate::schema_state::SqlQualifiedName;
use sqlparser::ast::{Value, ValueWithSpan};

#[test]
fn regclass_resolves_bare_qualified_oid_and_null_references() {
    let bare = reference(&parse_postgres_expression("'orders'::regclass").unwrap());
    assert!(matches!(
        bare,
        Some(Reference::Name(SqlQualifiedName { schema: None, name })) if name == "orders"
    ));

    let qualified = reference(&parse_postgres_expression("'app.orders'::regclass").unwrap());
    assert!(matches!(
        qualified,
        Some(Reference::Name(SqlQualifiedName { schema: Some(s), name })) if s == "app" && name == "orders"
    ));

    assert!(matches!(
        reference(&parse_postgres_expression("'16385'::regclass").unwrap()),
        Some(Reference::UnresolvedLiteral)
    ));
    assert!(matches!(
        reference(&parse_postgres_expression("'db.app.orders'::regclass").unwrap()),
        Some(Reference::UnresolvedLiteral)
    ));
    assert!(reference(&parse_postgres_expression("NULL::regclass").unwrap()).is_none());
    let dash = ValueWithSpan {
        value: Value::SingleQuotedString("-".into()),
        span: sqlparser::tokenizer::Span::empty(),
    };
    assert!(literal_reference(&dash).is_none());
}

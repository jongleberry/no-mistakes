use no_mistakes_postgres_sql::{erased_visit_fn, idents::ident_key};
use sqlparser::{
    ast::{DataType, Expr, Statement, Value},
    dialect::PostgreSqlDialect,
    parser::Parser,
};
use std::collections::BTreeSet;
use std::ops::ControlFlow;

pub(super) struct ViewDefinition<'a> {
    pub(super) definition: &'a str,
    pub(super) schema: &'a str,
    pub(super) enum_types: &'a BTreeSet<(String, String)>,
}

impl PartialEq for ViewDefinition<'_> {
    fn eq(&self, other: &Self) -> bool {
        let left = Canonical::parse(self.definition, self.schema, self.enum_types);
        let right = Canonical::parse(other.definition, other.schema, other.enum_types);
        left.exact == right.exact
            || (left.enum_literal_casts.is_empty() != right.enum_literal_casts.is_empty()
                && left.without_enum_literal_casts == right.without_enum_literal_casts)
    }
}

impl serde::Serialize for ViewDefinition<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.definition)
    }
}

struct Canonical {
    exact: String,
    without_enum_literal_casts: String,
    enum_literal_casts: BTreeSet<(String, String)>,
}

impl Canonical {
    fn parse(definition: &str, schema: &str, enum_types: &BTreeSet<(String, String)>) -> Self {
        let Some(mut statements) = parse_one(definition) else {
            return Self::unparsed(definition);
        };
        strip_schema_relations(&mut statements, schema);
        let exact = statements[0].to_string();
        let mut stripped = statements.clone();
        let mut enum_literal_casts = BTreeSet::new();
        let _: ControlFlow<()> = erased_visit_fn::visit_expressions_mut(&mut stripped, |expr| {
            if let Some(target) = enum_literal_cast(expr, schema, enum_types) {
                enum_literal_casts.insert(target);
                remove_cast(expr);
            }
            ControlFlow::Continue(())
        });
        Self {
            exact,
            without_enum_literal_casts: stripped[0].to_string(),
            enum_literal_casts,
        }
    }

    fn unparsed(definition: &str) -> Self {
        let definition = definition.trim().to_string();
        Self {
            exact: definition.clone(),
            without_enum_literal_casts: definition,
            enum_literal_casts: BTreeSet::new(),
        }
    }
}

fn parse_one(definition: &str) -> Option<Vec<Statement>> {
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, definition).ok()?;
    (statements.len() == 1).then_some(statements)
}

fn strip_schema_relations(statements: &mut [Statement], schema: &str) {
    for statement in statements {
        let _: ControlFlow<()> = erased_visit_fn::visit_relations_mut(statement, |name| {
            if name.0.len() > 1
                && name
                    .0
                    .first()
                    .and_then(|part| part.as_ident())
                    .is_some_and(|part| ident_key(part) == schema)
            {
                name.0.remove(0);
            }
            ControlFlow::Continue(())
        });
    }
}

fn enum_literal_cast(
    expr: &Expr,
    schema: &str,
    enum_types: &BTreeSet<(String, String)>,
) -> Option<(String, String)> {
    let Expr::Cast {
        expr: inner,
        data_type: DataType::Custom(name, _),
        ..
    } = expr
    else {
        return None;
    };
    if !matches!(
        inner.as_ref(),
        Expr::Value(value) if matches!(value.value, Value::SingleQuotedString(_))
    ) {
        return None;
    }
    let parts = name
        .0
        .iter()
        .filter_map(|part| part.as_ident().map(ident_key))
        .collect::<Vec<_>>();
    let target = match parts.as_slice() {
        [name] => (schema.to_string(), name.clone()),
        [schema, name] => (schema.clone(), name.clone()),
        _ => return None,
    };
    enum_types.contains(&target).then_some(target)
}

fn remove_cast(expr: &mut Expr) {
    let original = std::mem::replace(expr, Expr::Value(Value::Null.with_empty_span()));
    if let Expr::Cast { expr: inner, .. } = original {
        *expr = *inner;
    }
}

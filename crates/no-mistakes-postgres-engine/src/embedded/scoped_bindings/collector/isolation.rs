use no_mistakes_postgres_sql::statement_facts::SqlIsolation;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, Expression, ObjectPropertyKind, PropertyKind};

pub(super) fn from_initializer(init: &Expression<'_>) -> SqlIsolation {
    let mut init = unwrap_ts_wrappers(init);
    if let Expression::AwaitExpression(awaited) = init {
        init = unwrap_ts_wrappers(&awaited.argument);
    }
    match init {
        Expression::CallExpression(call) => from_argument(call.arguments.first()),
        _ => SqlIsolation::Unknown,
    }
}

pub(super) fn from_argument(argument: Option<&Argument<'_>>) -> SqlIsolation {
    let Some(Expression::ObjectExpression(options)) = argument
        .and_then(Argument::as_expression)
        .map(unwrap_ts_wrappers)
    else {
        return SqlIsolation::Unknown;
    };
    let mut level = None;
    for property in &options.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return SqlIsolation::Unknown;
        };
        let Some(key) = property.key.static_name().filter(|_| !property.computed) else {
            return SqlIsolation::Unknown;
        };
        if key != "isolationLevel" {
            continue;
        }
        let Expression::StringLiteral(value) = unwrap_ts_wrappers(&property.value) else {
            return SqlIsolation::Unknown;
        };
        if level.is_some() || property.kind != PropertyKind::Init {
            return SqlIsolation::Unknown;
        }
        level = Some(
            match no_mistakes_ts_facts::ast::js_literal(value)
                .to_ascii_lowercase()
                .as_str()
            {
                "serializable" => SqlIsolation::Serializable,
                "read committed" | "read uncommitted" | "repeatable read" => SqlIsolation::Other,
                _ => SqlIsolation::Unknown,
            },
        );
    }
    level.unwrap_or_default()
}

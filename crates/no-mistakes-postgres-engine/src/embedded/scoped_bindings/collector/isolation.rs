use no_mistakes_postgres_sql::statement_facts::SqlIsolation;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, Expression, ObjectPropertyKind, PropertyKind};

pub(super) struct Initializer {
    pub(super) factory: String,
    pub(super) call_start: u32,
    pub(super) isolation: SqlIsolation,
}

pub(super) fn from_initializer(init: &Expression<'_>) -> Option<Initializer> {
    let mut init = unwrap_ts_wrappers(init);
    if let Expression::AwaitExpression(awaited) = init {
        init = unwrap_ts_wrappers(&awaited.argument);
    }
    let Expression::CallExpression(call) = init else {
        return None;
    };
    let Expression::Identifier(factory) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    Some(Initializer {
        factory: factory.name.to_string(),
        call_start: call.span.start,
        isolation: from_argument(call.arguments.first()),
    })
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

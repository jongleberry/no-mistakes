use super::shared;
use oxc_ast::ast::Expression;

#[derive(Default, Clone)]
pub(crate) enum BrowserSetting {
    #[default]
    Missing,
    Inherit,
    Override(Option<String>),
}

impl BrowserSetting {
    pub(crate) fn unknown() -> Self {
        Self::Override(None)
    }

    pub(crate) fn is_unknown(&self) -> bool {
        matches!(self, Self::Override(None))
    }

    pub(crate) fn read(value: &Expression<'_>, source: &str, undefined: bool) -> Self {
        if undefined {
            Self::Inherit
        } else {
            Self::Override(shared::optional_string(value, source))
        }
    }

    // Direct project-level `baseURL` and `testIdAttribute` are a compatibility
    // extension for literal strings. Definitely non-string literals cannot
    // override them dynamically and safely inherit root, whereas opaque runtime
    // expressions stay unknown so callers never infer root defaults.
    pub(crate) fn read_direct(value: &Expression<'_>, source: &str, undefined: bool) -> Self {
        if undefined {
            return Self::Inherit;
        }
        if let Some(value) = shared::optional_string(value, source) {
            return Self::Override(Some(value));
        }
        if is_non_string_literal(value) {
            Self::Inherit
        } else {
            Self::Override(None)
        }
    }

    pub(crate) fn combine(self, direct: Option<Self>) -> Self {
        match self {
            Self::Missing => direct.unwrap_or_default(),
            setting => setting,
        }
    }

    pub(crate) fn into_option(self) -> Option<String> {
        match self {
            Self::Override(value) => value,
            Self::Missing | Self::Inherit => None,
        }
    }

    // A nested reset masks the direct compatibility field. An unreadable
    // override cannot safely fall back to either source.
    pub(crate) fn resolve(self, direct: Option<Self>, root: Option<String>) -> Option<String> {
        match self.combine(direct) {
            Self::Missing | Self::Inherit => root,
            Self::Override(value) => value,
        }
    }
}

fn is_non_string_literal(expression: &Expression<'_>) -> bool {
    use crate::codebase::ts_source::unwrap_ts_wrappers;
    use oxc_ast::ast::UnaryOperator;

    match unwrap_ts_wrappers(expression) {
        Expression::NullLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::NumericLiteral(_)
        | Expression::BigIntLiteral(_)
        | Expression::RegExpLiteral(_)
        | Expression::ObjectExpression(_)
        | Expression::ArrayExpression(_)
        | Expression::FunctionExpression(_)
        | Expression::ArrowFunctionExpression(_)
        | Expression::ClassExpression(_) => true,
        Expression::UnaryExpression(unary) => {
            matches!(
                unary.operator,
                UnaryOperator::LogicalNot
                    | UnaryOperator::UnaryPlus
                    | UnaryOperator::UnaryNegation
                    | UnaryOperator::BitwiseNot
            ) && is_non_string_literal(&unary.argument)
        }
        _ => false,
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

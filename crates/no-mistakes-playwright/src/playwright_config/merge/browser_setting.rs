use super::super::literals::optional_string;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, UnaryOperator};

#[derive(Default, Clone)]
pub enum BrowserSetting {
    #[default]
    Missing,
    Inherit,
    Override(Option<String>),
    // The setting could not be read statically, with the file and line of the
    // unreadable expression. Carried through resolution so callers can warn
    // with the config location when the unknown value matters.
    Unknown(std::sync::Arc<super::super::types::UnreadableBrowserSetting>),
}

impl BrowserSetting {
    pub fn is_unknown(&self) -> bool {
        matches!(self, Self::Override(None) | Self::Unknown(_))
    }

    // The provenance of an unreadable setting, when the parse recorded it.
    pub fn unreadable(&self) -> Option<super::super::types::UnreadableBrowserSetting> {
        match self {
            Self::Unknown(reading) => Some((**reading).clone()),
            _ => None,
        }
    }

    pub fn read(value: &Expression<'_>, source: &str, undefined: bool) -> Self {
        if undefined {
            Self::Inherit
        } else {
            Self::Override(optional_string(value, source))
        }
    }

    // Direct project-level `baseURL` and `testIdAttribute` are a compatibility
    // extension for literal strings. Definitely non-string literals cannot
    // override them dynamically and safely inherit root, whereas opaque runtime
    // expressions stay unknown so callers never infer root defaults.
    pub fn read_direct(value: &Expression<'_>, source: &str, undefined: bool) -> Self {
        if undefined {
            return Self::Inherit;
        }
        if let Some(value) = optional_string(value, source) {
            return Self::Override(Some(value));
        }
        if is_non_string_literal(value) {
            Self::Inherit
        } else {
            Self::Override(None)
        }
    }

    pub fn combine(self, direct: Option<Self>) -> Self {
        match (self, direct) {
            (Self::Missing, direct) => direct.unwrap_or_default(),
            (Self::Unknown(mut use_reading), Some(Self::Unknown(direct_reading)))
                if !direct_reading.written_urls.is_empty() =>
            {
                let reading = std::sync::Arc::make_mut(&mut use_reading);
                reading
                    .written_urls
                    .extend(direct_reading.written_urls.iter().cloned());
                reading.written_urls.sort();
                reading.written_urls.dedup();
                Self::Unknown(use_reading)
            }
            (setting, _) => setting,
        }
    }

    pub fn into_option(self) -> Option<String> {
        match self {
            Self::Override(value) => value,
            Self::Missing | Self::Inherit | Self::Unknown(_) => None,
        }
    }

    // A nested reset masks the direct compatibility field. An unreadable
    // override cannot safely fall back to either source.
    pub fn resolve(self, direct: Option<Self>, root: Option<String>) -> Option<String> {
        match self.combine(direct) {
            Self::Missing | Self::Inherit => root,
            Self::Override(value) => value,
            Self::Unknown(_) => None,
        }
    }
}

fn is_non_string_literal(expression: &Expression<'_>) -> bool {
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

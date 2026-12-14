use super::{StaticBool, StaticValue};

mod format;
mod numbers;
use format::github_format_number;
use numbers::{expression_number, json_number, string_equals, strip_parentheses};

impl StaticBool {
    pub(super) fn truthiness(self) -> Self {
        match self {
            Self::TruthyNonBoolean => Self::True,
            Self::Invalid => Self::Invalid,
            value => value,
        }
    }

    pub(super) fn negate(self) -> Self {
        match self {
            Self::False => Self::True,
            Self::True => Self::False,
            Self::TruthyNonBoolean => Self::False,
            Self::Invalid => Self::Invalid,
            Self::Unknown => Self::Unknown,
        }
    }
}

impl From<bool> for StaticBool {
    fn from(value: bool) -> Self {
        if value {
            Self::True
        } else {
            Self::False
        }
    }
}

pub(super) fn comparison_literal(operand: &str) -> Option<StaticValue> {
    let operand = strip_parentheses(operand.trim());
    if operand.eq_ignore_ascii_case("true") {
        return Some(StaticValue::Bool(true));
    }
    if operand.eq_ignore_ascii_case("false") {
        return Some(StaticValue::Bool(false));
    }
    if operand.eq_ignore_ascii_case("null") {
        return Some(StaticValue::Null);
    }
    if let Some(body) = super::literals::quoted_string_body(operand) {
        return Some(StaticValue::String(body.replace("''", "'")));
    }
    expression_number(operand).map(|_| StaticValue::Number(operand.to_string()))
}

impl StaticValue {
    pub(in crate::workflow) fn function_string(&self) -> Option<String> {
        match self {
            Self::Bool(value) => Some(value.to_string()),
            Self::String(value) => Some(value.clone()),
            Self::Number(value) => expression_number(value).map(|value| value.to_string()),
            Self::Null => Some(String::new()),
            Self::Sequence(_) => None,
            Self::Mapping => None,
            Self::MatrixMapping(_) => None,
            Self::NonStringable => None,
            Self::Invalid => None,
            Self::Unknown => None,
        }
    }

    pub(in crate::workflow) fn format_string(&self) -> Option<String> {
        match self {
            Self::Number(value) => expression_number(value).and_then(github_format_number),
            value => value.function_string(),
        }
    }

    pub(super) fn truthiness(self) -> StaticBool {
        match self {
            Self::Bool(value) => StaticBool::from(value),
            Self::String(value) => StaticBool::from(!value.is_empty()),
            Self::Number(value) => expression_number(&value)
                .map(|value| StaticBool::from(value != 0.0))
                .unwrap_or(StaticBool::Unknown),
            Self::Null => StaticBool::False,
            Self::Sequence(_) => StaticBool::TruthyNonBoolean,
            Self::Mapping => StaticBool::TruthyNonBoolean,
            Self::MatrixMapping(_) => StaticBool::TruthyNonBoolean,
            Self::NonStringable => StaticBool::Unknown,
            Self::Invalid => StaticBool::Invalid,
            Self::Unknown => StaticBool::Unknown,
        }
    }

    pub(super) fn equals(self, expected: &Self) -> StaticBool {
        if matches!(&self, Self::Invalid) || matches!(expected, Self::Invalid) {
            return StaticBool::Invalid;
        }
        if matches!(&self, Self::Unknown) || matches!(expected, Self::Unknown) {
            return StaticBool::Unknown;
        }
        match (&self, expected) {
            (Self::String(actual), Self::String(expected)) => {
                return string_equals(actual, expected)
                    .map_or(StaticBool::Unknown, StaticBool::from);
            }
            _ if std::mem::discriminant(&self) == std::mem::discriminant(expected) => {}
            _ => {
                return match (self.loose_number(), expected.clone().loose_number()) {
                    (Some(actual), Some(expected)) => StaticBool::from(actual == expected),
                    _ => StaticBool::False,
                };
            }
        }
        match (self, expected) {
            (Self::Bool(actual), Self::Bool(expected)) => StaticBool::from(actual == *expected),
            (Self::Number(actual), Self::Number(expected)) => {
                match (expression_number(&actual), expression_number(expected)) {
                    (Some(actual), Some(expected)) => StaticBool::from(actual == expected),
                    _ => StaticBool::Unknown,
                }
            }
            (Self::Null, Self::Null) => StaticBool::True,
            // GitHub only considers arrays equal when they are the same
            // instance. Each literal `fromJSON` call constructs a new array.
            (Self::Sequence(_), Self::Sequence(_)) => StaticBool::False,
            // Objects are likewise only equal when they are the same instance.
            (Self::Mapping, Self::Mapping) => StaticBool::False,
            (Self::MatrixMapping(actual), Self::MatrixMapping(expected)) => {
                StaticBool::from(actual == *expected)
            }
            _ => StaticBool::Unknown,
        }
    }

    pub(super) fn less_than(self, expected: &Self) -> StaticBool {
        if matches!(&self, Self::Invalid) || matches!(expected, Self::Invalid) {
            return StaticBool::Invalid;
        }
        if matches!(&self, Self::Unknown) || matches!(expected, Self::Unknown) {
            return StaticBool::Unknown;
        }
        match (self.loose_number(), expected.clone().loose_number()) {
            (Some(actual), Some(expected)) => StaticBool::from(actual < expected),
            _ => StaticBool::False,
        }
    }

    pub(super) fn less_than_or_equal(self, expected: &Self) -> StaticBool {
        if matches!(&self, Self::Invalid) || matches!(expected, Self::Invalid) {
            return StaticBool::Invalid;
        }
        if matches!(self, Self::Unknown) || matches!(expected, Self::Unknown) {
            return StaticBool::Unknown;
        }
        match (self.loose_number(), expected.clone().loose_number()) {
            (Some(actual), Some(expected)) => StaticBool::from(actual <= expected),
            _ => StaticBool::False,
        }
    }

    fn loose_number(self) -> Option<f64> {
        match self {
            Self::Bool(value) => Some(f64::from(u8::from(value))),
            Self::Number(value) => expression_number(&value),
            Self::String(value) if value.is_empty() => Some(0.0),
            Self::String(value) => json_number(&value),
            Self::Null => Some(0.0),
            Self::Sequence(_)
            | Self::Mapping
            | Self::MatrixMapping(_)
            | Self::NonStringable
            | Self::Invalid
            | Self::Unknown => None,
        }
    }
}

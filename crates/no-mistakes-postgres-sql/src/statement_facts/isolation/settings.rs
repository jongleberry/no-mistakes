use super::SqlIsolation;
use sqlparser::ast::{
    ContextModifier, Expr, ObjectName, ObjectNamePart, Reset, Set, TransactionIsolationLevel,
    TransactionMode, Value,
};

pub(super) enum Setting {
    Current(SqlIsolation),
    Session(SqlIsolation),
}

pub(super) fn setting(set: &Set) -> Option<Setting> {
    match set {
        Set::SetTransaction { modes, session, .. } => mode(modes).map(|level| {
            if *session {
                Setting::Session(level)
            } else {
                Setting::Current(level)
            }
        }),
        Set::SingleAssignment {
            scope,
            variable,
            values,
            ..
        } => {
            let level = match values.as_slice() {
                [Expr::Value(value)] => match &value.value {
                    Value::SingleQuotedString(value) => named_level(value),
                    _ => SqlIsolation::Unknown,
                },
                [Expr::Identifier(value)] => named_level(&value.value),
                _ => SqlIsolation::Unknown,
            };
            if has_name(variable, "transaction_isolation") {
                return Some(Setting::Current(level));
            }
            (has_name(variable, "default_transaction_isolation")
                && !matches!(scope, Some(ContextModifier::Local)))
            .then_some(Setting::Session(level))
        }
        _ => None,
    }
}

fn has_name(name: &ObjectName, expected: &str) -> bool {
    matches!(name.0.as_slice(), [ObjectNamePart::Identifier(name)] if name.value.eq_ignore_ascii_case(expected))
}

pub(super) fn resets_default(reset: &Reset) -> bool {
    match reset {
        Reset::ALL => true,
        Reset::ConfigurationParameter(name) => has_name(name, "default_transaction_isolation"),
        Reset::SessionAuthorization => false,
    }
}

pub(super) fn named_level(value: &str) -> SqlIsolation {
    if value.eq_ignore_ascii_case("serializable") {
        SqlIsolation::Serializable
    } else if ["read committed", "read uncommitted", "repeatable read"]
        .iter()
        .any(|level| value.eq_ignore_ascii_case(level))
    {
        SqlIsolation::Other
    } else {
        SqlIsolation::Unknown
    }
}

pub(super) fn mode(modes: &[TransactionMode]) -> Option<SqlIsolation> {
    modes.iter().rev().find_map(|mode| match mode {
        TransactionMode::IsolationLevel(TransactionIsolationLevel::Serializable) => {
            Some(SqlIsolation::Serializable)
        }
        TransactionMode::IsolationLevel(_) => Some(SqlIsolation::Other),
        TransactionMode::AccessMode(_) => None,
    })
}

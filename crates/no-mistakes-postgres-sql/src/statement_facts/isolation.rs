use sqlparser::ast::{
    ContextModifier, Expr, ObjectName, ObjectNamePart, Reset, Set, Statement,
    TransactionIsolationLevel, TransactionMode, Value,
};
use sqlparser::tokenizer::Location;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SqlIsolation {
    #[default]
    Unknown,
    Serializable,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SqlIsolationChanges {
    changes: Vec<(Location, State)>,
    effect: Option<SqlIsolation>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct State {
    active: Option<SqlIsolation>,
    inherited_override: Option<SqlIsolation>,
    session: SqlIsolation,
    start_session: Option<SqlIsolation>,
    ended_transaction: bool,
}

impl SqlIsolationChanges {
    pub(crate) fn collect(statements: &[Statement], locations: Option<&[Location]>) -> Self {
        let Some(locations) = locations.filter(|locations| locations.len() == statements.len())
        else {
            return Self::default();
        };
        let mut result = Self::default();
        let mut state = State::default();
        for (statement, &location) in statements.iter().zip(locations) {
            match statement {
                Statement::StartTransaction { modes, .. } if state.active.is_none() => {
                    state.active = Some(mode(modes).unwrap_or(state.session));
                    state.inherited_override = None;
                    state.start_session = Some(state.session);
                    result.effect = Some(SqlIsolation::Unknown);
                }
                Statement::Set(set) => {
                    let Some(setting) = setting(set) else {
                        continue;
                    };
                    match setting {
                        Setting::Current(level) => {
                            if state.active.is_some() {
                                state.active = Some(level);
                            } else if !state.ended_transaction {
                                state.inherited_override = Some(level);
                            }
                            result.effect = Some(level);
                        }
                        Setting::Session(level) => state.session = level,
                    }
                }
                Statement::Reset(reset) if resets_default(&reset.reset) => {
                    state.session = SqlIsolation::Unknown;
                }
                Statement::Commit { chain, .. } => {
                    state.finish(*chain);
                    result.effect = Some(SqlIsolation::Unknown);
                }
                Statement::Rollback {
                    chain,
                    savepoint: None,
                } => {
                    state.session = state.start_session.unwrap_or_default();
                    state.finish(*chain);
                    result.effect = Some(SqlIsolation::Unknown);
                }
                Statement::Rollback {
                    savepoint: Some(_), ..
                } => {
                    state.session = SqlIsolation::Unknown;
                }
                _ => continue,
            }
            result.changes.push((location, state));
        }
        result
    }

    pub fn after_call(&self) -> Option<SqlIsolation> {
        self.effect
    }

    pub fn at(&self, line: usize, column: usize, inherited: Option<SqlIsolation>) -> SqlIsolation {
        let index = self.changes.partition_point(|(location, _)| {
            (location.line as usize, location.column as usize) < (line, column)
        });
        match index {
            0 => inherited.unwrap_or_default(),
            _ => self.changes[index - 1].1.isolation(inherited),
        }
    }
}

impl State {
    fn finish(&mut self, chain: bool) {
        self.ended_transaction = true;
        self.inherited_override = None;
        if chain {
            self.start_session = Some(self.session);
        } else {
            self.active = None;
            self.start_session = None;
        }
    }

    fn isolation(self, inherited: Option<SqlIsolation>) -> SqlIsolation {
        self.active
            .or(inherited
                .filter(|_| !self.ended_transaction)
                .map(|level| self.inherited_override.unwrap_or(level)))
            .unwrap_or(self.session)
    }
}

enum Setting {
    Current(SqlIsolation),
    Session(SqlIsolation),
}

fn setting(set: &Set) -> Option<Setting> {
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

fn resets_default(reset: &Reset) -> bool {
    match reset {
        Reset::ALL => true,
        Reset::ConfigurationParameter(name) => has_name(name, "default_transaction_isolation"),
        Reset::SessionAuthorization => false,
    }
}

fn named_level(value: &str) -> SqlIsolation {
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

fn mode(modes: &[TransactionMode]) -> Option<SqlIsolation> {
    modes.iter().rev().find_map(|mode| match mode {
        TransactionMode::IsolationLevel(TransactionIsolationLevel::Serializable) => {
            Some(SqlIsolation::Serializable)
        }
        TransactionMode::IsolationLevel(_) => Some(SqlIsolation::Other),
        TransactionMode::AccessMode(_) => None,
    })
}

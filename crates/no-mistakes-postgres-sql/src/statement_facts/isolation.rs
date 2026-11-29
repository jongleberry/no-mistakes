mod settings;
use settings::{mode, resets_default, setting, Setting};
use sqlparser::ast::{DiscardObject, Statement};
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
    unlocated: bool,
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
            return Self {
                unlocated: statements.iter().any(changes_isolation),
                ..Self::default()
            };
        };
        let mut result = Self::default();
        let mut state = State::default();
        let mut savepoints = Vec::new();
        for (statement, &location) in statements.iter().zip(locations) {
            match statement {
                Statement::StartTransaction { modes, .. } => {
                    let level = mode(modes);
                    if state.active.is_none() {
                        state.active = Some(level.unwrap_or(state.session));
                        state.inherited_override = None;
                        state.start_session = Some(state.session);
                        result.effect = Some(level.unwrap_or_default());
                    } else if let Some(level) = level {
                        state.active = Some(level);
                        result.effect = Some(level);
                    }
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
                Statement::Discard {
                    object_type: DiscardObject::ALL,
                } if state.active.is_none() => {
                    state.session = SqlIsolation::Unknown;
                }
                Statement::Commit { chain, .. } => {
                    savepoints.clear();
                    result.effect = state.finish(*chain).or(result.effect);
                }
                Statement::Rollback {
                    chain,
                    savepoint: None,
                } => {
                    savepoints.clear();
                    if let Some(session) = state.start_session {
                        state.session = session;
                    } else if !state.ended_transaction {
                        state.session = SqlIsolation::Unknown;
                    }
                    result.effect = state.finish(*chain).or(result.effect);
                }
                Statement::Savepoint { name } => {
                    savepoints.push((crate::idents::ident_key(name), state, result.effect));
                    continue;
                }
                Statement::ReleaseSavepoint { name } => {
                    let name = crate::idents::ident_key(name);
                    if let Some(index) = savepoints.iter().rposition(|(saved, _, _)| *saved == name)
                    {
                        savepoints.truncate(index);
                    }
                    continue;
                }
                Statement::Rollback {
                    savepoint: Some(name),
                    ..
                } => {
                    let name = crate::idents::ident_key(name);
                    if let Some(index) = savepoints.iter().rposition(|(saved, _, _)| *saved == name)
                    {
                        let (_, saved_state, saved_effect) = &savepoints[index];
                        state = *saved_state;
                        result.effect = *saved_effect;
                        savepoints.truncate(index + 1);
                    } else {
                        state.session = SqlIsolation::Unknown;
                        state.active = Some(SqlIsolation::Unknown);
                        state.inherited_override = Some(SqlIsolation::Unknown);
                        result.effect = Some(SqlIsolation::Unknown);
                    }
                }
                _ => continue,
            }
            result.changes.push((location, state));
        }
        result
    }

    pub fn after_call(&self) -> Option<SqlIsolation> {
        self.effect
            .or(self.unlocated.then_some(SqlIsolation::Unknown))
    }

    pub fn at(&self, line: usize, column: usize, inherited: Option<SqlIsolation>) -> SqlIsolation {
        if self.unlocated {
            return SqlIsolation::Unknown;
        }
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
    fn finish(&mut self, chain: bool) -> Option<SqlIsolation> {
        if chain {
            self.start_session = Some(self.session);
            return self.active.or(self.inherited_override);
        }
        self.ended_transaction = true;
        self.inherited_override = None;
        self.active = None;
        self.start_session = None;
        Some(SqlIsolation::Unknown)
    }

    fn isolation(self, inherited: Option<SqlIsolation>) -> SqlIsolation {
        self.active
            .or(inherited
                .filter(|_| !self.ended_transaction)
                .map(|level| self.inherited_override.unwrap_or(level)))
            .unwrap_or(self.session)
    }
}

fn changes_isolation(statement: &Statement) -> bool {
    match statement {
        Statement::StartTransaction { .. }
        | Statement::Commit { .. }
        | Statement::Rollback { .. }
        | Statement::Discard {
            object_type: DiscardObject::ALL,
        } => true,
        Statement::Set(set) => setting(set).is_some(),
        Statement::Reset(reset) => resets_default(&reset.reset),
        _ => false,
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

mod effect;
mod set_config;
mod settings;
mod settings_table;
mod state;
pub use effect::SqlIsolationEffect;
use settings::{mode, resets_default, setting, Setting};
use sqlparser::ast::{DiscardObject, Statement};
use sqlparser::tokenizer::Location;
use state::State;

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
    batch: bool,
}

impl SqlIsolationChanges {
    pub(crate) fn collect(
        statements: &[Statement],
        locations: Option<&[Location]>,
        batch: bool,
    ) -> Self {
        let Some(locations) = locations.filter(|locations| locations.len() == statements.len())
        else {
            return Self {
                unlocated: statements.iter().any(changes_isolation),
                ..Self::default()
            };
        };
        let mut result = Self {
            batch,
            ..Self::default()
        };
        let mut state = State::default();
        let mut savepoints = Vec::new();
        for (statement, &location) in statements.iter().zip(locations) {
            match statement {
                Statement::StartTransaction { modes, .. } => {
                    let level = mode(modes);
                    if std::mem::take(&mut state.implicit) {
                        state.active = level.or(state.active);
                        state.start_session = Some(state.committed_session);
                        result.effect = state.active;
                    } else if state.active.is_none() {
                        state.active = Some(level.unwrap_or_else(|| state.current_default(batch)));
                        state.active_from_session = level.is_none() && !state.ended_transaction;
                        state.start_session = Some(state.current_default(batch));
                        if !state.active_from_session {
                            state.inherited_override = None;
                            result.effect = state.active;
                        }
                    } else if let Some(level) = level {
                        state.active = Some(level);
                        state.active_from_session = false;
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
                                state.active_from_session = false;
                            } else if !state.ended_transaction {
                                state.inherited_override = Some(level);
                            } else if batch {
                                state.active = Some(level);
                                state.implicit = true;
                            } else {
                                continue;
                            }
                            if !state.implicit {
                                result.effect = Some(level);
                            }
                        }
                        Setting::Session(level) => state.change_session(level, batch),
                    }
                }
                Statement::Query(query) => {
                    let Some(level) = set_config::default_isolation(query) else {
                        continue;
                    };
                    state.change_session(level, batch);
                }
                Statement::Update(update) if settings_table::may_change_default(update) => {
                    state.change_session(SqlIsolation::Unknown, batch);
                }
                Statement::Reset(reset) if resets_default(&reset.reset) => {
                    state.change_session(SqlIsolation::Unknown, batch);
                }
                Statement::Discard {
                    object_type: DiscardObject::ALL,
                } if state.active.is_none() => {
                    state.session = SqlIsolation::Unknown;
                    state.committed_session = SqlIsolation::Unknown;
                }
                Statement::Commit { chain, .. } => {
                    savepoints.clear();
                    state.committed_session = state.session;
                    result.effect = state.finish(*chain).or(result.effect);
                }
                Statement::Rollback {
                    chain,
                    savepoint: None,
                } => {
                    savepoints.clear();
                    state.session = state.start_session.unwrap_or(state.committed_session);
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
                        state.active_from_session = false;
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
            _ => self.changes[index - 1].1.isolation(inherited, self.batch),
        }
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
        Statement::Query(query) => set_config::default_isolation(query).is_some(),
        Statement::Reset(reset) => resets_default(&reset.reset),
        Statement::Update(update) => settings_table::may_change_default(update),
        _ => false,
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

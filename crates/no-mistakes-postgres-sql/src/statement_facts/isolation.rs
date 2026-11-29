use sqlparser::ast::{Set, Statement, TransactionIsolationLevel, TransactionMode};
use sqlparser::tokenizer::Location;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SqlIsolation {
    #[default]
    Unknown,
    Serializable,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SqlIsolationChanges(Vec<(Location, SqlIsolation)>);

impl SqlIsolationChanges {
    pub(crate) fn collect(statements: &[Statement], locations: Option<&[Location]>) -> Self {
        let Some(locations) = locations.filter(|locations| locations.len() == statements.len())
        else {
            return Self::default();
        };
        let mut changes = Vec::new();
        let mut default = SqlIsolation::Unknown;
        let mut active = None;
        for (statement, &location) in statements.iter().zip(locations) {
            match statement {
                Statement::StartTransaction { modes, .. } if active.is_none() => {
                    active = Some(mode(modes).unwrap_or(default));
                }
                Statement::Set(Set::SetTransaction { modes, session, .. }) => {
                    let Some(isolation) = mode(modes) else {
                        continue;
                    };
                    if *session {
                        default = isolation;
                    } else {
                        active = Some(isolation);
                    }
                }
                Statement::Commit { chain: false, .. }
                | Statement::Rollback {
                    chain: false,
                    savepoint: None,
                } => active = None,
                _ => continue,
            }
            changes.push((location, active.unwrap_or(default)));
        }
        Self(changes)
    }

    pub fn at(&self, line: usize, column: usize, initial: SqlIsolation) -> SqlIsolation {
        let index = self.0.partition_point(|(location, _)| {
            (location.line as usize, location.column as usize) < (line, column)
        });
        match index {
            0 => initial,
            _ => self.0[index - 1].1,
        }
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

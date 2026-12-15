use no_mistakes_postgres_engine::{EmbeddedSqlCall, SqlStatementFileFacts};
use no_mistakes_postgres_sql::statement_facts::{SqlIsolation, SqlIsolationEffect};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Open,
    Closed,
    Unknown,
}

#[derive(Clone, Copy)]
pub(super) struct Transaction {
    isolation: SqlIsolation,
    phase: Phase,
}

#[derive(Clone, Copy)]
pub(in super::super) enum Effects<'a> {
    Unknown,
    Parsed(&'a [SqlStatementFileFacts]),
}

impl<'a> Effects<'a> {
    pub(super) fn for_call(
        call: &EmbeddedSqlCall,
        versions: &'a [SqlStatementFileFacts],
        unresolved: bool,
    ) -> Option<Self> {
        if unresolved
            || call
                .variants
                .iter()
                .any(|version| version.variants_truncated)
        {
            return Some(Self::Unknown);
        }
        versions
            .iter()
            .any(|version| sql_effect(version).is_some())
            .then_some(Self::Parsed(versions))
    }
}

fn sql_effect(version: &SqlStatementFileFacts) -> Option<SqlIsolationEffect> {
    if version.parse_failed {
        Some(SqlIsolationEffect::Unknown)
    } else {
        version.lock_isolation.after_call_effect()
    }
}

impl Transaction {
    pub(super) fn open(isolation: SqlIsolation) -> Self {
        Self {
            isolation,
            phase: Phase::Open,
        }
    }

    fn apply(mut self, effect: Option<SqlIsolationEffect>) -> Self {
        match effect {
            Some(SqlIsolationEffect::Existing(isolation)) if self.phase == Phase::Open => {
                self.isolation = isolation;
            }
            Some(SqlIsolationEffect::Open(isolation)) => {
                self.phase = Phase::Open;
                if let Some(isolation) = isolation {
                    self.isolation = isolation;
                }
            }
            Some(SqlIsolationEffect::Closed) => {
                self.phase = Phase::Closed;
                self.isolation = SqlIsolation::Unknown;
            }
            Some(SqlIsolationEffect::Unknown) => {
                self.phase = Phase::Unknown;
                self.isolation = SqlIsolation::Unknown;
            }
            Some(SqlIsolationEffect::Existing(_)) | None => {}
        }
        self
    }

    fn join(self, other: Self) -> Self {
        let same_phase = self.phase == other.phase;
        Self {
            phase: if same_phase {
                self.phase
            } else {
                Phase::Unknown
            },
            isolation: if same_phase && self.isolation == other.isolation {
                self.isolation
            } else {
                SqlIsolation::Unknown
            },
        }
    }

    pub(super) fn record(&mut self, effect: Option<Effects<'_>>, definite: bool) -> SqlIsolation {
        let before = *self;
        if let Some(effect) = effect {
            let after = match effect {
                Effects::Unknown => before.apply(Some(SqlIsolationEffect::Unknown)),
                Effects::Parsed(versions) => versions
                    .iter()
                    .map(|version| before.apply(sql_effect(version)))
                    .reduce(Self::join)
                    .unwrap_or(before),
            };
            *self = if definite { after } else { before.join(after) };
        }
        before.isolation
    }
}

#[cfg(test)]
mod tests;

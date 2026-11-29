use crate::codebase::postgres::{EmbeddedSqlCall, SqlStatementFileFacts};
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_postgres_sql::statement_facts::{SqlIsolation, SqlIsolationEffect};

#[derive(Default)]
pub(super) struct Isolation {
    current: FxHashMap<(u32, u32), Transaction>,
    effects: FxHashMap<u32, Scopes>,
    loop_effects: FxHashSet<(u32, u32, u32)>,
}

#[derive(PartialEq, Eq)]
enum Phase {
    Open,
    Closed,
    Unknown,
}

struct Transaction {
    isolation: SqlIsolation,
    phase: Phase,
}

impl Transaction {
    fn apply(&mut self, effect: SqlIsolationEffect) {
        match effect {
            SqlIsolationEffect::Existing(isolation) if self.phase == Phase::Open => {
                self.isolation = isolation;
            }
            SqlIsolationEffect::Existing(_) => {}
            SqlIsolationEffect::Open(isolation) => {
                self.phase = Phase::Open;
                if let Some(isolation) = isolation {
                    self.isolation = isolation;
                }
            }
            SqlIsolationEffect::Closed => {
                self.phase = Phase::Closed;
                self.isolation = SqlIsolation::Unknown;
            }
            SqlIsolationEffect::Unknown => {
                self.phase = Phase::Unknown;
                self.isolation = SqlIsolation::Unknown;
            }
        }
    }
}

struct Scopes {
    first: u32,
    multiple: bool,
}

impl Isolation {
    pub(super) fn effect(
        &mut self,
        call: &EmbeddedSqlCall,
        versions: &[SqlStatementFileFacts],
        unresolved: bool,
    ) -> Option<SqlIsolationEffect> {
        let id = call.transaction_id?;
        let effect = effect(call, versions, unresolved)?;
        self.effects
            .entry(id)
            .and_modify(|scopes| scopes.multiple |= scopes.first != call.execution_scope)
            .or_insert(Scopes {
                first: call.execution_scope,
                multiple: false,
            });
        if let Some(start) = call.execution_loop {
            self.loop_effects.insert((id, call.execution_scope, start));
        }
        Some(effect)
    }

    pub(super) fn record(
        &mut self,
        call: &EmbeddedSqlCall,
        effect: Option<SqlIsolationEffect>,
    ) -> Option<SqlIsolation> {
        let id = transaction_id(call)?;
        let unknown = self
            .effects
            .get(&id)
            .is_some_and(|scopes| scopes.multiple || scopes.first != call.execution_scope);
        let current = self
            .current
            .entry((id, call.execution_scope))
            .or_insert(Transaction {
                isolation: call.transaction_isolation,
                phase: Phase::Open,
            });
        let inherited = if unknown
            || call.execution_loop.is_some_and(|start| {
                self.loop_effects
                    .contains(&(id, call.execution_scope, start))
            }) {
            SqlIsolation::Unknown
        } else {
            current.isolation
        };
        if let Some(effect) = effect {
            current.apply(match effect {
                effect if call.execution_unconditional && call.execution_awaited => effect,
                SqlIsolationEffect::Existing(_) => {
                    SqlIsolationEffect::Existing(SqlIsolation::Unknown)
                }
                _ => SqlIsolationEffect::Unknown,
            });
        }
        Some(inherited)
    }
}

fn transaction_id(call: &EmbeddedSqlCall) -> Option<u32> {
    call.transaction_id
        .filter(|_| call.executor_transaction_known)
}

fn effect(
    call: &EmbeddedSqlCall,
    versions: &[SqlStatementFileFacts],
    unresolved: bool,
) -> Option<SqlIsolationEffect> {
    if unresolved
        || call
            .variants
            .iter()
            .any(|version| version.variants_truncated)
    {
        return Some(SqlIsolationEffect::Unknown);
    }
    versions
        .iter()
        .map(|version| {
            if version.parse_failed {
                Some(SqlIsolationEffect::Unknown)
            } else {
                version.lock_isolation.after_call_effect()
            }
        })
        .reduce(|left, right| match (left, right) {
            (left, right) if left == right => left,
            (
                Some(SqlIsolationEffect::Existing(_)),
                Some(SqlIsolationEffect::Existing(_)) | None,
            )
            | (None, Some(SqlIsolationEffect::Existing(_))) => {
                Some(SqlIsolationEffect::Existing(SqlIsolation::Unknown))
            }
            _ => Some(SqlIsolationEffect::Unknown),
        })
        .flatten()
}

use crate::codebase::postgres::{EmbeddedSqlCall, SqlStatementFileFacts};
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_postgres_sql::statement_facts::{SqlIsolation, SqlIsolationEffect};

#[derive(Default)]
pub(super) struct Isolation {
    current: FxHashMap<(u32, u32), TransactionPaths>,
    effects: FxHashMap<u32, Scopes>,
    loop_effects: FxHashSet<(u32, u32, u32)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Open,
    Closed,
    Unknown,
}

#[derive(Clone, Copy)]
struct Transaction {
    isolation: SqlIsolation,
    phase: Phase,
}

struct TransactionPaths {
    current: Transaction,
    try_body: Option<(u32, Transaction)>,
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

    fn record(&mut self, effect: Option<SqlIsolationEffect>, definite: bool) -> SqlIsolation {
        let inherited = self.isolation;
        if let Some(effect) = effect {
            self.apply(match effect {
                effect if definite => effect,
                SqlIsolationEffect::Existing(_) => {
                    SqlIsolationEffect::Existing(SqlIsolation::Unknown)
                }
                _ => SqlIsolationEffect::Unknown,
            });
        }
        inherited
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
        let key = (id, call.execution_scope);
        let paths = self.current.entry(key).or_insert(TransactionPaths {
            current: Transaction {
                isolation: call.transaction_isolation,
                phase: Phase::Open,
            },
            try_body: None,
        });
        let inside_try = if let Some((start, definite)) = call.execution_try {
            let body = paths.try_body.get_or_insert((start, paths.current));
            if body.0 != start {
                *body = (start, paths.current);
            }
            Some(body.1.record(effect, definite && call.execution_awaited))
        } else {
            paths.try_body = None;
            None
        };
        let inherited = paths.current.record(
            effect,
            call.execution_unconditional && call.execution_awaited,
        );
        Some(
            if unknown
                || call.execution_loop.is_some_and(|start| {
                    self.loop_effects
                        .contains(&(id, call.execution_scope, start))
                })
            {
                SqlIsolation::Unknown
            } else {
                inside_try.unwrap_or(inherited)
            },
        )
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
            (Some(SqlIsolationEffect::Open(_)), Some(SqlIsolationEffect::Open(_))) => {
                Some(SqlIsolationEffect::Open(Some(SqlIsolation::Unknown)))
            }
            _ => Some(SqlIsolationEffect::Unknown),
        })
        .flatten()
}

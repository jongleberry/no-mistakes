use crate::codebase::postgres::{EmbeddedSqlCall, SqlStatementFileFacts};
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_postgres_sql::statement_facts::SqlIsolation;

#[derive(Default)]
pub(super) struct Isolation {
    current: FxHashMap<(u32, u32), SqlIsolation>,
    effects: FxHashMap<u32, Scopes>,
    loop_effects: FxHashSet<(u32, u32, u32)>,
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
    ) -> Option<SqlIsolation> {
        let id = transaction_id(call)?;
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
        effect: Option<SqlIsolation>,
    ) -> Option<SqlIsolation> {
        let id = transaction_id(call)?;
        let unknown = self
            .effects
            .get(&id)
            .is_some_and(|scopes| scopes.multiple || scopes.first != call.execution_scope);
        let current = self
            .current
            .entry((id, call.execution_scope))
            .or_insert(if unknown {
                SqlIsolation::Unknown
            } else {
                call.transaction_isolation
            });
        let inherited = if call.execution_loop.is_some_and(|start| {
            self.loop_effects
                .contains(&(id, call.execution_scope, start))
        }) {
            SqlIsolation::Unknown
        } else {
            *current
        };
        if let Some(effect) = effect {
            *current = if call.execution_unconditional && call.execution_awaited {
                effect
            } else {
                SqlIsolation::Unknown
            };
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
) -> Option<SqlIsolation> {
    if unresolved
        || call
            .variants
            .iter()
            .any(|version| version.variants_truncated)
    {
        return Some(SqlIsolation::Unknown);
    }
    let mut effects = versions.iter().map(|version| {
        if version.parse_failed {
            Some(SqlIsolation::Unknown)
        } else {
            version.lock_isolation.after_call()
        }
    });
    let first = effects.next()?;
    if effects.all(|effect| effect == first) {
        first
    } else {
        Some(SqlIsolation::Unknown)
    }
}

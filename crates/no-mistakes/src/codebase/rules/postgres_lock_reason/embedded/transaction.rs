use crate::codebase::postgres::{EmbeddedSqlCall, SqlStatementFileFacts};
use no_mistakes_postgres_sql::statement_facts::SqlIsolation;

#[derive(Default)]
pub(super) struct Isolation(crate::fx::FxHashMap<(u32, u32), SqlIsolation>);

impl Isolation {
    pub(super) fn record(
        &mut self,
        call: &EmbeddedSqlCall,
        versions: &[SqlStatementFileFacts],
        unresolved: bool,
    ) -> Option<SqlIsolation> {
        let id = call
            .transaction_id
            .filter(|_| call.executor_transaction_known)?;
        let current = self
            .0
            .entry((id, call.execution_scope))
            .or_insert(call.transaction_isolation);
        let inherited = *current;
        if let Some(effect) = effect(call, versions, unresolved) {
            *current = if call.execution_unconditional && call.execution_awaited {
                effect
            } else {
                SqlIsolation::Unknown
            };
        }
        Some(inherited)
    }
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

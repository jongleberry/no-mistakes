use no_mistakes_postgres_engine::fx::{FxHashMap, FxHashSet};
use no_mistakes_postgres_engine::{EmbeddedSqlCall, SqlStatementFileFacts};
use no_mistakes_postgres_sql::statement_facts::SqlIsolation;
mod state;
use state::{Effects, Transaction};

#[derive(Default)]
pub(super) struct Isolation {
    current: FxHashMap<(u32, u32), TransactionPaths>,
    effects: FxHashMap<u32, Scopes>,
    loop_effects: FxHashSet<(u32, u32, u32)>,
}

struct TransactionPaths {
    current: Transaction,
    try_body: Option<(u32, Transaction)>,
}

struct Scopes {
    first: u32,
    multiple: bool,
}

impl Isolation {
    pub(super) fn effect<'a>(
        &mut self,
        call: &EmbeddedSqlCall,
        versions: &'a [SqlStatementFileFacts],
        unresolved: bool,
    ) -> Option<Effects<'a>> {
        let id = call.transaction_id?;
        let effect = Effects::for_call(call, versions, unresolved)?;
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
        effect: Option<Effects<'_>>,
    ) -> Option<SqlIsolation> {
        let id = call.transaction_id?;
        let proven = call.executor_transaction_known;
        let effect = match (proven, effect) {
            (true, effect) => effect,
            (false, Some(_)) => Some(Effects::Unknown),
            (false, None) => return None,
        };
        let unknown = self
            .effects
            .get(&id)
            .is_some_and(|scopes| scopes.multiple || scopes.first != call.execution_scope);
        let key = (id, call.execution_scope);
        let paths = self.current.entry(key).or_insert(TransactionPaths {
            current: Transaction::open(call.transaction_isolation),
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
        proven.then_some(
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

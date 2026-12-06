use std::sync::Arc;

use no_mistakes_postgres_engine::hooks::{EngineHooks, MetricsObserver};

use crate::diagnostics::InvocationObserver;

struct PostgresMetricsObserver(Arc<InvocationObserver>);

impl MetricsObserver for PostgresMetricsObserver {
    fn increment(&self, metric: &'static str, amount: u64) {
        self.0.increment(metric, amount);
    }

    fn verbose(&self) -> bool {
        self.0.verbose()
    }
}

struct NoMistakesPostgresEngineHooks;

impl EngineHooks for NoMistakesPostgresEngineHooks {
    fn current_observer(&self) -> Option<Arc<dyn MetricsObserver>> {
        crate::diagnostics::current()
            .map(|observer| Arc::new(PostgresMetricsObserver(observer)) as Arc<dyn MetricsObserver>)
    }

    fn has_matching_disable_directive(&self, source: &str, line: u32, rule_id: &str) -> bool {
        crate::codebase::ts_source::matching_disable_directive(source, Some(line), rule_id)
            .is_some()
    }
}

static POSTGRES_ENGINE_HOOKS: NoMistakesPostgresEngineHooks = NoMistakesPostgresEngineHooks;

pub(crate) fn ensure_registered() {
    no_mistakes_postgres_engine::hooks::register_hooks(&POSTGRES_ENGINE_HOOKS);
}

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
}

static POSTGRES_ENGINE_HOOKS: NoMistakesPostgresEngineHooks = NoMistakesPostgresEngineHooks;

pub(crate) fn ensure_registered() {
    no_mistakes_postgres_engine::hooks::register_hooks(&POSTGRES_ENGINE_HOOKS);
}

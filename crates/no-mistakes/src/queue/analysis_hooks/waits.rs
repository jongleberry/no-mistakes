use crate::codebase::ts_source::facts::TsFactContext;
use crate::queue::extract::{
    needs_dispatch_scoping, needs_enqueue_scoping, needs_job_id_scoping, needs_rate_limit_scoping,
    needs_scheduler_scoping, needs_wait_scoping, waits_in_scope,
};
use std::path::Path;

pub(super) fn semantic_demand(
    path: &Path,
    context: &TsFactContext,
    source: &str,
    needs_semantic: bool,
) -> (bool, bool) {
    let record_waits = waits_in_scope(
        path,
        &context.root,
        &context.queue_factory_roles.wait_scopes,
    );
    let build_semantic = needs_semantic
        && (!context.queue_factory_roles.single_flight.is_empty()
            || source.contains("__dirname")
            || source.contains("Worker")
            || context
                .queue_factory_roles
                .worker
                .iter()
                .any(|role| source.contains(role.callee.as_str()))
            || needs_dispatch_scoping(source)
            || needs_job_id_scoping(source)
            || needs_enqueue_scoping(source, &context.queue_factory_roles)
            || needs_rate_limit_scoping(source)
            || needs_scheduler_scoping(source, &context.queue_factory_roles)
            || (record_waits && needs_wait_scoping(source, &context.queue_factory_roles)));
    (record_waits, build_semantic)
}

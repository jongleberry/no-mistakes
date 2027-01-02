pub use crate::extract_model::{FileFacts, ProducerSite, WorkerSite};
use crate::extract_visitor::QueueVisitor;
use oxc_ast::ast::Program;
use oxc_semantic::Scoping;
use std::collections::{HashMap, HashSet};
use std::path::Path;

pub use super::enqueue_wrapper::needs_scoping as needs_enqueue_scoping;

pub fn needs_dispatch_scoping(source: &str) -> bool {
    no_mistakes_ts_facts::commonjs::may_need_scoping(source)
        || source.contains("Broadcast")
        || (source.contains("class") && source.contains("new "))
        || (source.contains("name") || source.contains('\\'))
            && (source.contains("==") || source.contains("!=") || source.contains("switch"))
}
pub fn needs_job_id_scoping(source: &str) -> bool {
    source.contains("jobId") || source.contains('\\')
}
pub fn needs_rate_limit_scoping(source: &str) -> bool {
    let bytes = source.as_bytes();
    super::extract_prefilter::contains_bytes(bytes, b"import")
        && (super::extract_prefilter::contains_bytes(bytes, b"rateLimit")
            || super::extract_prefilter::contains_bytes(bytes, b"RateLimitError")
            || super::extract_prefilter::contains_bytes(bytes, b"throw")
            || bytes.contains(&b'\\'))
}
pub fn needs_scheduler_scoping(
    source: &str,
    roles: &no_mistakes_rule_kernel::config::queues::QueueFactoryRoles,
) -> bool {
    !roles.job_scheduler.is_empty()
        && (source.contains('\\')
            || roles
                .job_scheduler
                .iter()
                .any(|role| source.contains(&role.callee)))
}

pub fn extract_program_with_scoping(
    path: &Path,
    source: &str,
    program: &Program<'_>,
    factory_names: &[String],
    roles: &no_mistakes_rule_kernel::config::queues::QueueFactoryRoles,
    record_waits: bool,
    scoping: Option<&Scoping>,
) -> FileFacts {
    extract_queue_facts(
        path,
        source,
        program,
        factory_names,
        roles,
        record_waits,
        scoping,
    )
    .facts
    .into()
}

fn extract_queue_facts<'a>(
    path: &'a Path,
    source: &'a str,
    program: &'a Program<'a>,
    factory_names: &'a [String],
    roles: &'a no_mistakes_rule_kernel::config::queues::QueueFactoryRoles,
    record_waits: bool,
    scoping: Option<&'a Scoping>,
) -> QueueVisitor<'a> {
    let index = super::extract_factory::queue_index(program, roles);
    let fields = super::class_fields::FieldQueues::plan(
        index.class_fields,
        program,
        roles,
        factory_names,
        &index.object_bindings,
        scoping,
    );
    let scheduler_factories = if scoping.is_some() && needs_scheduler_scoping(source, roles) {
        super::extract_factory::scheduler_factories(program, roles)
    } else {
        Default::default()
    };
    let wrapper_mutations = super::enqueue_wrapper::Mutations::collect(
        program,
        &index.object_bindings,
        !index.processor_consts.enums.is_empty()
            || roles.enqueue.iter().any(|role| role.positional().is_none()),
    );
    let mut visitor = QueueVisitor {
        path,
        source,
        queue_require: index.queue_require,
        static_require: index.static_require,
        requires: no_mistakes_ts_facts::commonjs::Requires::new(scoping),
        facts: Default::default(),
        sender_imports: Default::default(),
        processor_consts: index.processor_consts,
        const_strings: HashMap::new(),
        dispatch_strings: Default::default(),
        job_id_consts: Default::default(),
        job_id_flows: Default::default(),
        job_id_queues: Default::default(),
        job_id_pending: Vec::new(),
        track_publishers: source.contains("publish") || source.contains("export"),
        binding_is_const: false,
        queue_classes: HashSet::new(),
        worker_classes: HashSet::new(),
        flow_classes: HashSet::new(),
        flow_bindings: fields.flows.iter().copied().collect(),
        non_queue_declarations: HashSet::new(),
        configured_factory_names: factory_names,
        roles,
        queue_name_index: HashMap::new(),
        wrapper_mutations,
        wrapper_factories: super::enqueue_wrapper::factories(program, roles, scoping),
        forwarding: super::extract_visitor::forwarding::implementations(program, roles),
        enqueue_factories: HashMap::new(),
        worker_factories: HashMap::new(),
        scheduler_factories,
        object_bindings: index.object_bindings,
        fields,
        job_frames: Vec::new(),
        record_waits: record_waits && wait_scope::may_have_waits(source, roles),
        scoping,
        wait_aliases: Default::default(),
        claimed_processors: Vec::new(),
        active_processor: None,
        current_case: None,
        entry_guard: None,
        sweep_labels: Vec::new(),
        single_flight: Default::default(),
        namespace_imports: HashMap::new(),
        processor_spans: index.processor_spans,
        workers: Default::default(),
        dispatch_scopes: HashSet::new(),
        function_stack: Vec::new(),
        top_level_callables: 0,
        worker_rate_limit: Default::default(),
        shared_rate_limit: super::extract_visitor::RateLimitState::new(
            scoping.is_some() && needs_rate_limit_scoping(source),
        ),
    };
    super::number_scope::seed_program(&mut visitor, program);
    super::extract_processor::exports::index(&mut visitor, program);
    visitor.note_wrapper_replacements(program);
    super::enqueue_wrapper::returned::index(&mut visitor, program);
    visitor.visit_with_members(program);
    visitor.publish_commonjs(program);
    visitor.publish_exports(program);
    super::enqueue_wrapper::returned::finish(&mut visitor, program);
    super::extract_factory::resolve_default_function(&mut visitor.facts, program);
    visitor.workers.settle(
        &mut visitor.facts,
        visitor.worker_rate_limit.worker_indices(),
    );
    visitor.bind_class_fields();
    super::extract_factory::publish_reexported_queues(&mut visitor.facts, program);
    super::single_flight::finish(&mut visitor);
    super::enqueue_wrapper::returned::settle_bodies(&mut visitor);
    if !visitor.non_queue_declarations.is_empty() {
        // Job options and producer edges must agree on proven non-queue receivers.
        visitor.facts.job_option_sites.retain(|site| {
            !matches!(
                site.binding,
                Some(crate::extract_model::ProducerBinding::Local(at))
                    if visitor.non_queue_declarations.contains(&at)
            )
        });
        visitor.facts.producers.retain(|producer| {
            !matches!(
                producer.binding,
                crate::extract_model::ProducerBinding::Local(at)
                    if visitor.non_queue_declarations.contains(&at)
            )
        });
    }
    super::enqueue_wrapper::collect_exports(&mut visitor, program);
    super::extract_job_id::finish(&mut visitor);
    super::extract_worker_rate_limit::finish(&mut visitor, program);
    visitor.collect_rate_limit_exports(program);
    // Retained for every module through graph resolution. Drop spare slots
    // once all imports and sender constructions have been collected.
    visitor.facts.compact_imports(&visitor.sender_imports.slots);
    visitor.facts.returned.calls.shrink_to_fit();
    visitor.finish_shared_rate_limits();
    super::number_scope::finish_opaque(&mut visitor.facts);
    super::extract_processor::finish(&mut visitor);
    super::job_options::finish(&mut visitor.facts, &visitor.object_bindings);
    super::job_state::collect(&mut visitor, program);
    visitor
}
#[cfg(test)]
mod tests;
#[path = "wait_scope.rs"]
mod wait_scope;
pub use wait_scope::{needs_wait_scoping, waits_in_scope, WaitScopes};

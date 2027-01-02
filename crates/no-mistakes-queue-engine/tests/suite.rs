#[path = "queue_suite/common.rs"]
mod common;
#[path = "queue_suite/debounce_ttl_review.rs"]
mod debounce_ttl_review;
#[path = "queue_suite/enqueue_wrapper_exports.rs"]
mod enqueue_wrapper_exports;
#[path = "queue_suite/enqueue_wrappers.rs"]
mod enqueue_wrappers;
#[path = "queue_suite/factory_detectors.rs"]
mod factory_detectors;
#[path = "queue_suite/factory_false_positives.rs"]
mod factory_false_positives;
#[path = "queue_suite/factory_reexports.rs"]
mod factory_reexports;
#[path = "queue_suite/factory_roles.rs"]
mod factory_roles;
#[path = "queue_suite/job_id.rs"]
mod job_id;
#[path = "queue_suite/job_options.rs"]
mod job_options;
#[path = "queue_suite/job_options_flow.rs"]
mod job_options_flow;
#[path = "queue_suite/job_options_followups.rs"]
mod job_options_followups;
#[path = "queue_suite/job_options_policy.rs"]
mod job_options_policy;
#[path = "queue_suite/job_retention.rs"]
mod job_retention;
#[path = "queue_suite/job_state.rs"]
mod job_state;
#[path = "queue_suite/priority_mix.rs"]
mod priority_mix;
#[path = "queue_suite/processor_dispatch.rs"]
mod processor_dispatch;
#[path = "queue_suite/processor_fallback.rs"]
mod processor_fallback;
#[path = "queue_suite/processor_identifiers.rs"]
mod processor_identifiers;
#[path = "queue_suite/processor_pairs.rs"]
mod processor_pairs;
#[path = "queue_suite/project.rs"]
mod project;
#[path = "queue_suite/resolver.rs"]
mod resolver;
#[path = "queue_suite/scheduler_template.rs"]
mod scheduler_template;
#[path = "queue_suite/shared_rate_limit.rs"]
mod shared_rate_limit;
#[path = "queue_suite/single_flight.rs"]
mod single_flight;
#[path = "queue_suite/wait_scopes.rs"]
mod wait_scopes;
#[path = "queue_suite/worker_rate_limit.rs"]
mod worker_rate_limit;

#[test]
fn build_filter_rejects_an_invalid_glob() {
    let error = no_mistakes_queue_engine::graph_model::build_filter(&["[".to_string()]);
    assert!(error.is_err(), "{error:?}");
}

#[path = "queue_suite/broadcast_review.rs"]
mod broadcast_review;
#[path = "queue_suite/glide_review.rs"]
mod glide_review;
#[path = "queue_suite/glide_template_scope.rs"]
mod glide_template_scope;
#[path = "queue_suite/member_fields.rs"]
mod member_fields;
#[path = "queue_suite/producer_sites.rs"]
mod producer_sites;

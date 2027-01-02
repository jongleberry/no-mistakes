use crate::extract_helpers::JobFrame;
use crate::extract_model::FileData;
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
use oxc_syntax::symbol::SymbolId;
use std::collections::{HashMap, HashSet};
use std::path::Path;

use super::forwarding;
use super::owners::WorkerOwners;
use super::processor::ProcessorBindings;
use super::rate_limit;

pub(crate) struct QueueVisitor<'a> {
    pub path: &'a Path,
    pub source: &'a str,
    pub facts: FileData,
    pub sender_imports: crate::enqueue_wrapper::returned::imports::Pending<'a>,
    pub processor_consts: ProcessorBindings<'a>,
    pub const_strings: HashMap<String, String>,
    pub dispatch_strings: FxHashMap<SymbolId, String>,
    pub job_id_consts: FxHashMap<SymbolId, String>,
    pub job_id_flows: FxHashSet<SymbolId>,
    pub job_id_queues: FxHashSet<SymbolId>,
    pub job_id_pending: Vec<crate::extract_job_id::PendingCheck>,
    pub track_publishers: bool,
    pub binding_is_const: bool,
    pub queue_classes: HashSet<String>,
    pub worker_classes: HashSet<String>,
    pub flow_classes: HashSet<String>,
    pub flow_bindings: HashSet<u32>,
    pub non_queue_declarations: HashSet<u32>,
    pub configured_factory_names: &'a [String],
    pub roles: &'a no_mistakes_rule_kernel::config::queues::QueueFactoryRoles,
    pub queue_name_index: HashMap<String, usize>,
    pub wrapper_mutations: crate::enqueue_wrapper::Mutations,
    pub wrapper_factories: crate::enqueue_wrapper::Factories<'a>,
    pub forwarding: FxHashMap<u32, forwarding::Forwarding>,
    pub enqueue_factories: HashMap<String, (usize, usize, Option<usize>)>,
    pub worker_factories: HashMap<String, (usize, usize)>,
    pub scheduler_factories: FxHashMap<SymbolId, usize>,
    pub object_bindings: crate::object_bindings::ObjectBindings<'a>,
    pub fields: crate::class_fields::FieldQueues<'a>,
    pub job_frames: Vec<JobFrame>,
    pub record_waits: bool,
    pub scoping: Option<&'a oxc_semantic::Scoping>,
    pub wait_aliases: FxHashMap<SymbolId, u32>,
    pub current_case: Option<crate::dedup_case::DedupCase>,
    pub entry_guard: Option<u32>,
    pub sweep_labels: Vec<String>,
    pub single_flight: crate::single_flight::State,
    pub queue_require: bool,
    pub static_require: bool,
    pub requires: no_mistakes_ts_facts::commonjs::Requires<'a>,
    pub namespace_imports: HashMap<String, String>,
    pub processor_spans: Vec<(u32, u32, u32)>, // (start, end, worker declaration start)
    pub claimed_processors: Vec<usize>,
    pub active_processor: Option<u32>, // Function start of its parameters.
    pub workers: WorkerOwners,
    pub dispatch_scopes: HashSet<u32>, // Functions that noted a job.
    pub function_stack: Vec<u32>,
    pub top_level_callables: u32,
    pub worker_rate_limit: crate::extract_worker_rate_limit::State,
    pub shared_rate_limit: rate_limit::State,
}

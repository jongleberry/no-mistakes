use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
pub(crate) mod class_fields;
pub use class_fields::{ClassFieldFacts, HeldNote, BOUND_DEFAULT};
mod shared;
pub use shared::FileFacts;
mod enqueue_priority;
pub use enqueue_priority::EnqueuePriority;
mod factory_defaults;
mod job_options;
mod job_state;
mod ordering_key;
mod queue_library;
pub use job_state::{JobStatePattern, JobStateSite};
mod rate_limit;
pub mod usage;
mod worker;
mod worker_rate_limit;
pub mod wrapper;
pub use self::{ordering_key::OrderingKey, queue_library::QueueLibrary};
pub use factory_defaults::{
    FactoryArgOptions, FactoryBodyDefaults, FactoryCallRef, FactoryDefaultsFacts, Passthrough,
    PassthroughKind,
};
pub use job_options::{
    JobOptionEvidence, JobOptionFinding, JobOptionSite, JobOptionSpread, QueueDefaultOptions,
    RequiredJobOptions, RetentionEvidence, RetentionValue, UnboundedRetentionPolicy,
};
pub use rate_limit::{RateLimitExport, RateLimitSite, RateLimitSiteKind};
pub use worker::{ProcessorModule, SweepCall, WorkerSite};
pub use worker_rate_limit::{ExportedWorkerBinding, WorkerRateLimitCall, WorkerRateLimitTarget};
#[derive(Debug, Clone)]
pub struct ImportBinding {
    pub local: String,
    pub imported: String,
    pub source: String,
}

#[derive(Debug, Clone)]
pub struct ProducerSite {
    pub file: PathBuf,
    pub line: usize,
    pub binding: ProducerBinding,
    pub job: Option<String>,
    /// Local name of an imported string constant used as the job name.
    pub job_import: Option<String>,
    pub raw_job: Option<String>,
    /// Index of the worker (factory, `new Worker` or class) whose processor enqueues this.
    pub worker_index: Option<usize>,
    /// Ordering key for concurrency one. Templates retain their static parts.
    pub ordering_key: Option<OrderingKey>,
    /// The add reuses the active job's dedup id or job id. Judged after queue resolution.
    pub self_dedup: bool,
    pub dedup_case: Option<crate::dedup_case::DedupCase>,
    /// Byte offset shared by the alternative templates of one scheduler call.
    pub scheduler_start: Option<u32>,
    pub glide_only: bool,
    pub possible: bool,
    /// Only the job name is uncertain. The queue stays certain for queue-wide checks.
    pub job_possible: bool,
    /// Static `priority` on this enqueue. `Dynamic` makes the queue abstain.
    pub priority: EnqueuePriority,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProducerBinding {
    Unknown,
    Named(String),
    Local(u32),
    Flow(String),
    QueueName(String),
}

#[derive(Debug, Clone)]
pub enum LocalQueue {
    Known(String),
    ImportedName(String),
    ImportedQueue(String),
}

#[derive(Debug, Clone)]
pub enum JobIdQueue {
    Named(ProducerBinding),
    Namespace { source: String, exported: String },
}

#[derive(Debug, Clone)]
pub struct LocalCheck {
    pub line: usize,
    pub kind: String,
    pub job: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone)]
pub(crate) struct UnresolvedProcessorPath {
    pub worker_line: usize,
    pub argument_line: usize,
}

#[derive(Debug, Default, Clone)]
pub struct FileData {
    pub(crate) forwarding: crate::factory_coverage::ForwardingSites,
    pub imports: Vec<ImportBinding>,
    pub namespace_imports: HashMap<String, String>,
    pub(crate) returned: crate::enqueue_wrapper::returned::Returned,
    pub enqueue_wrappers: Vec<wrapper::WrapperSite>,
    pub stable_exported_strings: HashMap<String, String>,
    pub explicit_enqueue_exports: HashSet<String>,
    pub blocked_enqueue_exports: HashSet<String>,
    pub exported_enqueue_properties: HashMap<String, HashMap<String, String>>,
    pub queue_bindings: HashMap<String, String>,
    /// Module queue binding name to the declaration id used for provenance.
    pub queue_binding_declarations: HashMap<String, u32>,
    pub queue_declarations: HashMap<u32, LocalQueue>,
    pub queue_declaration_libraries: HashMap<u32, QueueLibrary>,
    pub queue_exports: HashMap<String, String>,
    /// Values exported directly by a declaration in this module.
    pub exported_values: HashSet<String>,
    /// Identifier initializers keyed by exported variable, resolved after all imports are known.
    pub exported_initializers: HashMap<String, String>,
    /// Local identifier referenced by `export default <ident>`.
    pub default_export_alias: Option<String>,
    pub producers: Vec<ProducerSite>,
    pub workers: Vec<WorkerSite>,
    /// Imported alternatives by worker index, resolved with the ordinary processor catalog.
    pub processor_alternatives: HashMap<usize, Vec<ProcessorModule>>,
    /// Registrations with a proven unfiltered local alternative.
    pub local_all_jobs: HashSet<usize>,
    pub diagnostics: Vec<(usize, String)>,
    pub policy_notes: Vec<(usize, &'static str, crate::types::DiagnosticKind)>,
    pub debounce_ttl_abstentions: Vec<usize>,
    /// Exported `NAME = "value"` strings other files can import.
    pub exported_strings: HashMap<String, String>,
    /// Module-level string constants, exported or not, kept for named export lists and re-exports.
    pub named_job_strings: HashMap<String, String>,
    /// Exported bindings declared with `let` or `var`.
    pub mutable_exported_strings: HashSet<String>,
    /// During extraction, all named imports. Afterward, only overrides and aliases.
    pub string_imports: HashMap<String, (String, String)>,
    /// Separate re-exports from `string_imports` to preserve same-named local imports.
    pub export_from: HashMap<String, (String, String)>,
    /// `RateLimitError` throws and `.rateLimit()` calls inside a processor.
    pub rate_limits: Vec<RateLimitSite>,
    /// Export classifications for resolving `RateLimitError` through local barrels.
    pub rate_limit_exports: HashMap<String, RateLimitExport>,
    /// Local queue binding whose name argument is an imported identifier.
    pub pending_queue_bindings: HashMap<String, String>,
    /// `(exported name, local binding)` aliases. Private imported-queue aliases are in `imported_queue_aliases`.
    pub reexports: Vec<(String, String)>,
    pub imported_queue_aliases: HashMap<String, String>,
    /// `export * from` specifiers. Lookup copies queue exports through these.
    pub star_exports: Vec<String>,
    /// Static `job.name` / `case` names in this file, used when it is an imported processor.
    pub referenced_jobs: Vec<String>,
    pub(crate) commonjs: crate::extract_processor::exports::CommonJs,
    pub(crate) dispatch: HashMap<String, crate::extract_processor::exports::Dispatch>,
    /// Local names of imported constants in those comparisons, resolved after all exports are known.
    pub referenced_job_imports: Vec<String>,
    pub(crate) dedup_job_imports: Vec<String>,
    pub(crate) case_members: HashMap<(String, String), Option<String>>,
    pub(crate) resolved_job_imports: HashMap<String, Option<String>>,
    /// A job-name use outside a comparison or switch label with a literal or resolved constant keeps imported processors open.
    pub referenced_jobs_dynamic: bool,
    pub processes_other_names: bool,
    pub has_default_function: bool,
    pub default_function_name: Option<String>,
    /// The default function's input was covered by the job-name visitor.
    pub tracked_default_job: bool,
    pub(crate) unresolved_processor_paths: Vec<UnresolvedProcessorPath>,
    pub checks: Vec<LocalCheck>,
    pub job_id_sites: Vec<(JobIdQueue, LocalCheck)>,
    /// Same-file `const` integers seen while extracting this file.
    pub const_numbers: HashMap<String, f64>,
    /// Bindings whose bulk enqueue list was not a closed list of object literals.
    pub opaque_priority_bindings: HashSet<ProducerBinding>,
    /// Resolved `(queue file, queue name)` pairs filled after binding resolution.
    pub opaque_priority_queues: Vec<(PathBuf, String)>,
    pub job_option_sites: Vec<JobOptionSite>,
    pub queue_defaults: Vec<QueueDefaultOptions>,
    /// Configured factory calls whose queue name did not resolve, with their defaults.
    pub unnamed_factory_queues: HashMap<u32, JobOptionEvidence>,
    pub factory_defaults: FactoryDefaultsFacts,
    pub class_fields: ClassFieldFacts,
    pub job_option_findings: Vec<JobOptionFinding>,
    pub has_queue_package_import: bool,
    pub worker_rate_limits: Vec<WorkerRateLimitCall>,
    pub worker_bindings: HashMap<String, ExportedWorkerBinding>,
    pub worker_exports: HashMap<String, ExportedWorkerBinding>,
    pub worker_import_aliases: HashMap<String, String>,
    pub worker_namespace_exports: HashMap<String, (String, String)>,
    pub job_state_sites: Vec<JobStateSite>,
    pub worker_class_imports: HashMap<String, String>,
    pub worker_class_namespaces: HashMap<String, (String, String)>,
    pub worker_constructed_aliases: HashMap<String, String>,
    pub worker_constructed_namespaces: HashMap<String, (String, String)>,
}
#[cfg(test)]
#[path = "ordering_key_tests.rs"]
mod ordering_key_tests;

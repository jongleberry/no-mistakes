use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct SweepCall {
    pub case: String,
    pub line: usize,
    /// Import specifier shown in findings. Resolution rewrites local imports to their module path.
    pub module: String,
    pub export: String,
    /// Resolved module identity used for grouping. Extraction leaves this empty.
    pub identity: String,
    /// Whether the import specifier and export matched the configuration before resolution.
    pub configured: bool,
    /// Whether the imported export name appeared in any `queues.singleFlight` entry.
    pub matches_configured_name: bool,
    /// Whether resolving a local module's defining export failed.
    pub origin_unresolved: bool,
    /// Export names encountered before resolution failed.
    pub unresolved_exports: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct WorkerSite {
    pub file: PathBuf,
    pub line: usize,
    pub queue_name: Option<String>,
    /// Local identifier of a queue-name argument that is imported, not a literal.
    pub queue_name_import: Option<String>,
    pub jobs: Vec<String>,
    /// Local names of imported string constants compared with `job.name`.
    pub job_imports: Vec<String>,
    /// Dispatch is dynamic for a reason other than a pending imported constant.
    pub dynamic_dispatch: bool,
    pub processor_specifier: Option<String>,
    pub processor_file: Option<PathBuf>,
    pub sweep_calls: Vec<SweepCall>, // Direct single-flight calls of dispatch cases.
    pub wildcard: bool,
    pub class_worker: bool, // `extends Worker` or `@Processor`.
}

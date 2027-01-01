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
pub struct ProcessorModule {
    pub source: String,
    /// Selected export, if the argument identifies a single export.
    pub export: Option<String>,
}

impl ProcessorModule {
    pub(crate) fn selects_default(&self, processor: &super::FileFacts) -> bool {
        let Some(export) = &self.export else {
            return false;
        };
        if export == "default" {
            return true;
        }
        // Only a local export can alias the declared default function. An
        // export-from with the same spelling selects another module's binding.
        let Some(default) = &processor.default_function_name else {
            return false;
        };
        !processor.export_from.contains_key(export)
            && ((export == default && processor.exported_values.contains(export))
                || processor
                    .reexports
                    .iter()
                    .any(|(name, local)| name == export && default == local))
    }

    pub(crate) fn uncertain_dispatch(&self, processor: &super::FileFacts) -> bool {
        processor.referenced_jobs_dynamic
            || (processor.processes_other_names && !self.selects_default(processor))
            || (processor.has_default_function
                && self.selects_default(processor)
                && !processor.tracked_default_job)
    }
}

#[derive(Debug, Clone)]
pub struct WorkerFactory {
    /// Imported namespace binding for `namespace.createWorker`, when used.
    pub namespace: Option<String>,
    /// Local factory callee, or the member name for a namespace call.
    pub callee: String,
}

#[derive(Debug, Clone)]
pub struct WorkerSite {
    pub file: PathBuf,
    pub library: Option<super::QueueLibrary>,
    pub line: usize,
    pub queue_name: Option<String>,
    /// Local identifier of a queue-name argument that is imported, not a literal.
    pub queue_name_import: Option<String>,
    pub broadcast: bool,
    pub broadcast_uncertain: bool,
    /// The configured worker factory that declared this site.
    pub worker_factory: Option<WorkerFactory>,
    /// Factory parameter forwarded as the broadcast constructor options object.
    pub broadcast_options_parameter: Option<usize>,
    pub subjects: Vec<String>,
    pub subject_imports: Vec<String>,
    pub subjects_unreadable: bool,
    pub jobs: Vec<String>,
    /// Local names of imported string constants compared with `job.name`.
    pub job_imports: Vec<String>,
    /// Dispatch is dynamic for a reason other than a pending imported constant.
    pub dynamic_dispatch: bool,
    pub processor_specifier: Option<ProcessorModule>,
    pub processor_file: Option<PathBuf>,
    pub sweep_calls: Vec<SweepCall>, // Direct single-flight calls of dispatch cases.
    pub wildcard: bool,
    /// A local callable or a choice of processors, possibly all imported.
    pub local_processor: bool,
    /// At least one local or imported processor body was read.
    pub dispatch_read: bool,
    /// A processor is unreadable, unresolved, or has uncertain job dispatch.
    pub dispatch_uncertain: bool,
    pub class_worker: bool, // `extends Worker` or `@Processor`.
}

impl WorkerSite {
    pub(crate) fn accepts_all_jobs(&self, processor: &super::FileFacts) -> bool {
        (self.jobs.is_empty() || processor.processes_other_names)
            && self
                .processor_specifier
                .as_ref()
                .is_some_and(|module| module.selects_default(processor))
            && processor.tracked_default_job
            && !processor.referenced_jobs_dynamic
    }
}

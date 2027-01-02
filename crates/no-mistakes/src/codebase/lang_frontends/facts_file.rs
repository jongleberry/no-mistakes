#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[doc(hidden)]
pub struct LangFileFacts {
    pub path: PathBuf,
    pub jvm: Option<Box<super::jvm::JvmFile>>,
    pub go_types: Option<Box<super::go_interfaces::Types>>,
    pub php_names: Option<Box<SubjectSymbols>>,
    pub go_names: Option<Box<SubjectSymbols>>,
    pub python_symbols: Option<Box<super::python_symbol_types::PythonSymbols>>,
    pub package: Option<String>,
    pub module: Option<String>,
    pub imports: Vec<String>,
    pub import_lines: BTreeMap<String, u32>,
    pub uncertain_ruby_load: bool,
    pub resolved_imports: Vec<PathBuf>,
    /// Declarations reached by name, excluding files already in `resolved_imports`.
    pub named_imports: Vec<PathBuf>,
    pub path_modules: Vec<String>,
    pub declarations: Vec<String>,
    pub declaration_lines: Vec<u32>,
    pub declaration_kinds: Vec<&'static str>,
    pub capture_lines: BTreeMap<String, u32>,
    pub re_exports: Vec<super::declaration_lines::ReExportAlias>,
    pub references: Vec<String>,
    /// Files that forward a router through an ambiguous registration call.
    pub mount_relays: BTreeMap<usize, BTreeSet<PathBuf>>,
    /// Raw handlers affected by a mount gap, indexed by registration line.
    pub mount_handlers: BTreeMap<usize, BTreeSet<(PathBuf, super::http_evidence::NativeRouteFact)>>,
    pub route_diagnostics: Vec<(usize, String)>,
    pub route_parents: Vec<(PathBuf, Option<String>, usize)>,
    pub route_targets: BTreeSet<PathBuf>,
    pub route_handlers: Vec<(String, String)>,
    pub routes: Vec<super::http_evidence::NativeRouteFact>,
    pub http_calls: Vec<String>,
    pub http_call_facts: Vec<super::http_evidence::NativeHttpCallFact>,
    pub queue_enqueues: Vec<String>,
    pub queue_workers: Vec<String>,
    pub enqueue_lines: Vec<usize>,
    pub worker_lines: Vec<usize>,
    pub mods: Vec<String>,
    pub go_embeds: Vec<String>,
    /// Literal read targets, resolved against the visible inventory at graph projection.
    pub runtime_files: Vec<PathBuf>,
    /// Links traversed by resolve(), independent of the final read target.
    pub runtime_links: Vec<PathBuf>,
    pub runtime_dirs: Vec<PathBuf>,
}

impl LangFileFacts {
    pub(crate) fn jvm_namespace(&self) -> Option<&str> {
        self.module
            .as_deref()
            .map(|module| module.rsplit_once('.').map_or("", |(ns, _)| ns))
    }
}

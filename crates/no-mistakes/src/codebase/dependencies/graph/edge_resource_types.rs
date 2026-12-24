use crate::codebase::ts_resources::{
    ResourceCall, ResourceCallKind, ResourceDiagnosticKind, ResourcePath, ResourcePathBase,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum ResourceResolutionKey {
    Exact(PathBuf),
    /// A file, or else the TypeScript source that emits it.
    Emitted(PathBuf),
    Directory(PathBuf),
    Glob { cwd: PathBuf, pattern: String },
}

#[derive(Debug, Clone)]
struct ResolvedResourceCall {
    consumer: PathBuf,
    key: ResourceResolutionKey,
    site: ResourceCallSite,
    eager: bool,
    module_closure: bool,
}

/// A URL is a reference to the file wherever it stands: no read has to run.
fn names_module_url(call: &ResourceCall) -> bool {
    matches!(call.kind, ResourceCallKind::ModuleUrl | ResourceCallKind::WorkerUrl)
}

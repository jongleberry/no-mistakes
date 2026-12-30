use crate::codebase::ts_resolver::{emitted_module_paths, module_url_candidates};
use crate::codebase::ts_resources::{
    ResourceCall, ResourceCallKind, ResourceDiagnosticKind, ResourcePath, ResourcePathBase,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum ResourceResolutionKey {
    Exact(PathBuf),
    FirstExisting(Vec<PathBuf>),
    HtmlBundle(PathBuf),
    /// The first of these paths that has a file: the file, and the TypeScript sources
    /// that emit it.
    Emitted(Vec<PathBuf>),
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

/// The paths that a module URL in a consumer can name, best first.
type ModuleUrlCandidates<'a> = dyn Fn(&Path, &ResourceCall) -> Vec<PathBuf> + Sync + 'a;

/// A URL is a reference to the file wherever it stands: no read has to run.
fn names_module_url(call: &ResourceCall) -> bool {
    matches!(call.kind, ResourceCallKind::ModuleUrl | ResourceCallKind::WorkerUrl)
}

struct ResourceResolvers<'a> {
    links: Option<&'a LinkedInputs>,
    module_urls: &'a ModuleUrlCandidates<'a>,
    session: &'a crate::codebase::analysis_session::AnalysisSession,
}

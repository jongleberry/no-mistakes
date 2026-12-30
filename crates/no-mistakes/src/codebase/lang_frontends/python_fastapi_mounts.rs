#[derive(Clone, Debug, PartialEq, Eq)]
enum FastApiPrefix {
    Literal(String),
    Unreadable(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum FastApiRouterRef {
    Local(String),
    Qualified(String),
    Unresolvable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FastApiRouterInfo {
    is_app: bool,
    prefix: FastApiPrefix,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FastApiInclude {
    parent: FastApiRouterRef,
    child: FastApiRouterRef,
    prefix: FastApiPrefix,
    line: usize,
}

#[derive(Default, Clone, Debug)]
struct FastApiFileMounts {
    routers: BTreeMap<String, FastApiRouterInfo>,
    local_routes: Vec<(String, super::super::http_evidence::NativeRouteFact)>,
    includes: Vec<FastApiInclude>,
    unfollowed_passes: Vec<(String, usize)>,
}

type FastApiEdge = (Option<(PathBuf, String)>, String, PathBuf, usize);
type FastApiIncoming = BTreeMap<(PathBuf, String), Vec<FastApiEdge>>;
type FastApiUnreadable = BTreeSet<(PathBuf, String)>;
type FastApiGaps = Vec<(PathBuf, usize, String)>;

fn resolve_fastapi_ref(
    facts: &LangFactMap,
    names: &BTreeMap<PathBuf, Names>,
    modules: &Modules,
    source: &Path,
    target: &FastApiRouterRef,
) -> Option<(PathBuf, String)> {
    match target {
        FastApiRouterRef::Local(name) => Some((source.to_path_buf(), name.clone())),
        FastApiRouterRef::Qualified(q) => {
            let (module, object) = q.rsplit_once('.')?;
            let provider = imported_file(facts, modules, names, source, module)?;
            let (owner, visible) = visible_provider(modules, names, provider, object)?;
            visible
                .fastapi
                .routers
                .contains_key(object)
                .then(|| (owner.to_path_buf(), object.to_owned()))
        }
        FastApiRouterRef::Unresolvable => None,
    }
}

include!("python_fastapi_link.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "python_fastapi_mounts_tests.rs"]
mod fastapi_mounts_tests;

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
    unfollowed_passes: Vec<(FastApiRouterRef, usize)>,
}

type FastApiEdge = (Option<(PathBuf, String)>, String, PathBuf, usize);
type FastApiIncoming = BTreeMap<(PathBuf, String), Vec<FastApiEdge>>;
type FastApiUnreadable = BTreeMap<(PathBuf, String), Vec<(PathBuf, usize)>>;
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

fn collect_fastapi_mounts(
    facts: &LangFactMap,
    names: &BTreeMap<PathBuf, Names>,
    modules: &Modules,
) -> (FastApiIncoming, FastApiUnreadable, FastApiGaps) {
    let mut incoming: FastApiIncoming = BTreeMap::new();
    let mut unreadable = FastApiUnreadable::new();
    let mut gaps = Vec::new();
    let mut unknown = BTreeMap::<_, Vec<_>>::new();
    for (source, scope) in names {
        for inc in &scope.fastapi.includes {
            let child = resolve_fastapi_ref(facts, names, modules, source, &inc.child);
            let parent = resolve_fastapi_ref(facts, names, modules, source, &inc.parent);
            if parent.is_none() && child.is_none() && scope.fastapi.routers.is_empty() {
                continue;
            }
            if child.is_none() {
                if let Some(package) = facts.files.get(source).and_then(|f| f.package.as_ref()) {
                    let line = match inc.prefix {
                        FastApiPrefix::Unreadable(line) => line,
                        FastApiPrefix::Literal(_) => inc.line,
                    };
                    unknown
                        .entry(package)
                        .or_default()
                        .push((source.clone(), line));
                }
            }
            let prefix = match &inc.prefix {
                FastApiPrefix::Unreadable(line) => {
                    if let Some(child) = child {
                        unreadable
                            .entry(child)
                            .or_default()
                            .push((source.clone(), *line));
                    }
                    gaps.push((source.clone(), *line, format!(
                        "Cannot resolve FastAPI include_router prefix on line {line}. Mounted route prefixes may be missing."
                    )));
                    continue;
                }
                FastApiPrefix::Literal(prefix) => prefix,
            };
            match (parent, child) {
                (Some(parent), Some(child)) => incoming.entry(child).or_default().push((
                    Some(parent),
                    prefix.clone(),
                    source.clone(),
                    inc.line,
                )),
                (Some(_), None) => gaps.push((source.clone(), inc.line, format!(
                    "Cannot resolve FastAPI include_router target on line {}. Mounted route prefixes may be missing.",
                    inc.line
                ))),
                (None, Some(child)) => {
                    gaps.push((source.clone(), inc.line, format!(
                        "Cannot resolve FastAPI include_router receiver on line {}; applying known prefix only.",
                        inc.line
                    )));
                    incoming.entry(child).or_default().push((
                        None,
                        prefix.clone(),
                        source.clone(),
                        inc.line,
                    ));
                }
                (None, None) => gaps.push((source.clone(), inc.line, format!(
                    "Cannot resolve FastAPI include_router receiver or target on line {}. Mounted route prefixes may be missing.",
                    inc.line
                ))),
            }
        }
        for (name, info) in &scope.fastapi.routers {
            if let FastApiPrefix::Unreadable(line) = info.prefix {
                unreadable
                    .entry((source.clone(), name.clone()))
                    .or_default()
                    .push((source.clone(), line));
                gaps.push((source.clone(), line, format!(
                    "Cannot resolve FastAPI router prefix on line {line}. Mounted route prefixes may be missing."
                )));
            }
        }
        for (reference, line) in &scope.fastapi.unfollowed_passes {
            let Some((owner, name)) = resolve_fastapi_ref(facts, names, modules, source, reference)
            else {
                continue;
            };
            if names[&owner]
                .fastapi
                .routers
                .get(&name)
                .is_none_or(|info| info.is_app)
            {
                continue;
            }
            unreadable
                .entry((owner, name.clone()))
                .or_default()
                .push((source.clone(), *line));
            gaps.push((source.clone(), *line, format!(
                "FastAPI router `{name}` is passed to a call that cannot be followed on line {line}. Mounted route prefixes may be missing."
            )));
        }
    }
    // Only after seeing every literal include can we exclude known mounts.
    for (path, scope) in names {
        let Some(sites) = facts
            .files
            .get(path)
            .and_then(|f| f.package.as_ref())
            .and_then(|package| unknown.get(package))
        else {
            continue;
        };
        for (name, router) in &scope.fastapi.routers {
            let node = (path.clone(), name.clone());
            if !router.is_app && !incoming.contains_key(&node) {
                unreadable.entry(node).or_default().extend_from_slice(sites);
            }
        }
    }
    (incoming, unreadable, gaps)
}

include!("python_fastapi_inheritance.rs");
include!("python_fastapi_link.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "python_fastapi_mounts_tests.rs"]
mod fastapi_mounts_tests;

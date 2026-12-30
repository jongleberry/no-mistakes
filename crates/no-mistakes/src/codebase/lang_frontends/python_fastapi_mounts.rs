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

include!("python_fastapi_link.rs");

pub const ROUTE_HELPER_REF_PATTERN_MARKER: &str = "{route_helper}";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RouteRefKind {
    Navigation,
    #[default]
    Request,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RouteRef {
    pub pattern: String,
    pub file: String,
    pub line: u32,
    pub method: Option<String>,
    pub kind: RouteRefKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteHelper {
    pub name: String,
    pub patterns: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteHelperImport {
    pub local: String,
    pub imported: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteHelperRef {
    pub callee: String,
    pub wrapper_pattern: Option<String>,
    pub file: String,
    pub line: u32,
    pub method: Option<String>,
    pub kind: RouteRefKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PlaywrightTestOrigin {
    Playwright,
    Imported { source: String, imported: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlaywrightFixtureKind {
    Page,
    Request,
    Namespace,
}

type FixtureList = Vec<(String, PlaywrightFixtureKind)>;
type FixtureCallback = (PlaywrightTestOrigin, FixtureList);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaywrightTestExport {
    pub exported: String,
    pub origin: PlaywrightTestOrigin,
    pub fixtures: Vec<(String, PlaywrightFixtureKind)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaywrightRequestTarget {
    RootRelative(String),
    BaseUrlPrefixed(String),
    Relative(String),
    AbsoluteUrl(String),
    ContextUrl(String),
    Unreadable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaywrightRequestCall {
    pub file: String,
    pub line: u32,
    pub method: Option<String>,
    pub target: PlaywrightRequestTarget,
    pub origin: PlaywrightTestOrigin,
    pub custom_fixture: Option<(String, PlaywrightFixtureKind)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlaywrightRouteFacts {
    /// Already resolved references retained separately for test-only client sources.
    pub direct_refs: Vec<RouteRef>,
    pub requests: Vec<PlaywrightRequestCall>,
    pub test_exports: Vec<PlaywrightTestExport>,
    pub star_reexports: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RouteRefFacts {
    pub playwright: PlaywrightRouteFacts,
    pub route_refs: Vec<RouteRef>,
    pub route_helpers: Vec<RouteHelper>,
    pub route_helper_imports: Vec<RouteHelperImport>,
    pub route_helper_refs: Vec<RouteHelperRef>,
}

/// Scan `source` for route references. Returns a Vec of RouteRef.
pub fn extract_route_refs(source: &str, file: &str) -> Vec<RouteRef> {
    extract_route_ref_facts(source, file).route_refs
}

pub fn extract_route_ref_facts(source: &str, file: &str) -> RouteRefFacts {
    let allocator = Allocator::default();
    let source_type =
        no_mistakes_ts_facts::ast::source_type(Path::new(file)).unwrap_or(SourceType::tsx());
    let ret = no_mistakes_ts_facts::ast::parse(Path::new(file), &allocator, source, source_type);

    extract_route_ref_facts_from_program(&ret.program, source, file)
}

pub fn extract_route_refs_from_program(
    program: &Program<'_>,
    source: &str,
    file: &str,
) -> Vec<RouteRef> {
    extract_route_ref_facts_from_program(program, source, file).route_refs
}

pub fn extract_route_ref_facts_from_program(
    program: &Program<'_>,
    source: &str,
    file: &str,
) -> RouteRefFacts {
    let fetch_env = crate::fetch_method::FetchMethodEnv::from_program(program, source);
    extract_route_ref_facts_from_program_with_env(program, source, file, &fetch_env)
}

pub fn extract_route_ref_facts_from_program_with_env<'a>(
    program: &Program<'a>,
    source: &str,
    file: &str,
    fetch_env: &crate::fetch_method::FetchMethodEnv<'_, 'a>,
) -> RouteRefFacts {
    let route_helper_imports = collect_route_helper_imports(program);
    let route_helpers = collect_route_helpers(program, &route_helper_imports);
    let (route_refs, route_helper_refs, playwright) = collect_program_refs(
        program,
        source,
        file,
        &route_helpers,
        &route_helper_imports,
        fetch_env,
    );
    let (test_exports, star_reexports) = collect_playwright_test_exports(program);

    RouteRefFacts {
        playwright: PlaywrightRouteFacts {
            test_exports,
            star_reexports,
            ..playwright
        },
        route_refs,
        route_helpers,
        route_helper_imports,
        route_helper_refs,
    }
}

#[derive(Clone, Default)]
struct RouterBindings<'a> {
    objects: Rc<HashSet<&'a str>>,
    methods: Rc<HashSet<&'a str>>,
    redirects: Rc<HashSet<&'a str>>,
    axios: Rc<HashSet<&'a str>>,
    url_shadowed: bool,
    fetch_shadowed: bool,
    playwright_tests: Rc<HashMap<&'a str, PlaywrightTestOrigin>>,
    playwright_request: Rc<HashMap<&'a str, RequestClient>>,
    playwright_request_factory: Rc<HashSet<&'a str>>,
    playwright_namespaces: Rc<HashMap<&'a str, PlaywrightTestOrigin>>,
    playwright_pages: Rc<HashMap<&'a str, PlaywrightTestOrigin>>,
    playwright_base_urls: Rc<HashSet<&'a str>>,
    playwright_merge_tests: Rc<HashSet<&'a str>>,
    playwright_request_types: Rc<HashSet<&'a str>>,
    playwright_page_types: Rc<HashSet<&'a str>>,
    playwright_ns_types: Rc<HashSet<&'a str>>,
    playwright_type_aliases: Rc<HashMap<&'a str, Vec<(String, PlaywrightFixtureKind)>>>,
    playwright_local_fixtures: Rc<HashMap<&'a str, Vec<(String, PlaywrightFixtureKind)>>>,
    playwright_candidate_fixtures: Rc<HashMap<&'a str, (PlaywrightTestOrigin, String)>>,
}

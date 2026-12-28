use super::config::UnresolvedRoot;
use super::RULE_ID;
use no_mistakes_core::codebase::dependencies::graph::ResolvedCallSite;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::config::v2::schema::RuleDef;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

const FIX: &str = "enumerate a path under a fixtures directory or a mkdtemp directory the test owns, and run repository-wide policy in static CI";

pub(super) fn live(
    root: &Path,
    application: &RuleDef,
    site: &ResolvedCallSite,
    why: &str,
    origin: Option<&no_mistakes_core::codebase::ts_source::module_facts::arguments::PathOrigin>,
) -> RuleFinding {
    let message = if let Some(dir) = super::provenance::scan_directory(origin, site, root) {
        format!("live repository scan: `{}` interprets module directory `{dir}` as glob syntax and can match sibling directories. Fix: {}.", site.source_callee, super::provenance::GLOB_FIX)
    } else {
        format!(
            "live repository scan: `{}` enumerates {why}, and a test root reaches it. Live trees change with unrelated files. Fix: {FIX}.",
            site.source_callee
        )
    };
    build(root, application, site, message, "live repository scan")
}

pub(super) fn parameter(
    root: &Path,
    application: &RuleDef,
    site: &ResolvedCallSite,
    cause: &super::owned::Cause,
) -> RuleFinding {
    build(
        root,
        application,
        site,
        format!(
            "unresolved root: `{}` enumerates a directory whose root is a parameter, but {}. Fix: {}. As a last option, add `no-mistakes-disable-next-line {RULE_ID}` with a reason.",
            site.source_callee,
            cause.detail(root),
            cause.fix(),
        ),
        "unresolved root",
    )
}

pub(super) fn environment(
    root: &Path,
    application: &RuleDef,
    site: &ResolvedCallSite,
    cause: &super::owned::EnvCause,
) -> RuleFinding {
    build(
        root,
        application,
        site,
        cause.message(root, &site.source_callee),
        "unresolved root",
    )
}

pub(super) fn unresolved(
    root: &Path,
    application: &RuleDef,
    site: &ResolvedCallSite,
    why: &str,
) -> RuleFinding {
    build(
        root,
        application,
        site,
        format!(
            "unresolved root: `{}` enumerates a directory, but {why}, so it cannot be shown to be bounded. Fix: build a `const` fixture path or owned mkdtemp root inside the enumerating function, or supply it through every statically resolved test caller (use vi.stubEnv for env roots). As a last option, add `no-mistakes-disable-next-line {RULE_ID}` with a reason.",
            site.source_callee
        ),
        "unresolved root",
    )
}

pub(super) fn unresolved_require(
    root: &Path,
    application: &RuleDef,
    file: &Path,
    line: u32,
    specifier: &str,
    computed: bool,
) -> RuleFinding {
    let expression = if computed {
        format!("require({specifier})")
    } else {
        format!("require(\"{specifier}\")")
    };
    let why = if computed {
        "uses a computed module name that this analysis cannot resolve"
    } else {
        "binds a directory enumerator under a name this analysis cannot follow"
    };
    RuleFinding { causes: Vec::new(),
        rule: RULE_ID.to_string(),
        file: relative_slash_path(root, file),
        line: line as usize,
        message: application.with_message(format!(
            "unresolved root: `{expression}` {why}, so its roots cannot be shown to be bounded. Fix: use a statically named import and enumerate a path under a fixtures or owned temporary directory, or add `no-mistakes-disable-next-line {RULE_ID}` with a reason."
        )),
        import: Some(expression),
        target: Some("unresolved root".to_string()), uncovered_lines: Vec::new()
    }
}

pub(super) fn unresolved_findings(
    diagnostics: &mut AnalysisDiagnostics,
    policy: UnresolvedRoot,
) -> &mut Vec<RuleFinding> {
    match policy {
        UnresolvedRoot::Report => &mut diagnostics.findings,
        UnresolvedRoot::Advise => &mut diagnostics.advisories,
    }
}

pub(super) fn unresolved_dispatch(
    root: &Path,
    application: &RuleDef,
    site: &ResolvedCallSite,
    expression: &str,
) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: relative_slash_path(root, &site.file),
        line: site.line as usize,
        message: application.with_message({
            format!(
                "unresolved root: `{expression}` dispatches a registry that holds a scanning function, but the key is not a static string, so the scanner cannot be named. Fix: call the helper directly and pass an owned root from the caller. As a last option, add `no-mistakes-disable-next-line {RULE_ID}` with a reason."
            )
        }),
        import: Some(expression.to_string()),
        target: Some("unresolved root".to_string()),
    }
}

pub(super) fn build(
    root: &Path,
    application: &RuleDef,
    site: &ResolvedCallSite,
    default: String,
    target: &str,
) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: relative_slash_path(root, &site.file),
        line: site.line as usize,
        message: application.with_message(default),
        import: Some(site.source_callee.clone()),
        target: Some(target.to_string()),
    }
}

// A runner group supplies evidence about a scan. The same invocation can have
// different caller blockers in different projects. Match symbol_block::route's
// preference for a reference to the exact function over a namespace import.
#[derive(Default)]
pub(super) struct CallerFindings(
    no_mistakes_core::fx::FxHashMap<(std::path::PathBuf, u32), (bool, RuleFinding)>,
);

impl CallerFindings {
    pub(super) fn record(
        &mut self,
        root: &Path,
        application: &RuleDef,
        site: &ResolvedCallSite,
        cause: &super::owned::Cause,
    ) {
        use no_mistakes_rules_testing::test_no_live_repository_scan::cause::CauseKind;
        let indirect = cause.kind != CauseKind::NonDirectReference;
        let finding = parameter(root, application, site, cause);
        let key = (site.file.clone(), site.offset);
        if self.0.get(&key).is_none_or(|(priority, prior)| {
            (indirect, &finding.message) < (*priority, &prior.message)
        }) {
            self.0.insert(key, (indirect, finding));
        }
    }

    pub(super) fn adds_sites(&self, known: &Self) -> bool {
        self.0.keys().any(|key| !known.0.contains_key(key))
    }

    pub(super) fn into_findings(self) -> impl Iterator<Item = RuleFinding> {
        self.0.into_values().map(|(_, finding)| finding)
    }
}

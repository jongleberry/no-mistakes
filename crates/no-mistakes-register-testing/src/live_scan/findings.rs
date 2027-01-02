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
    ctx: &super::evaluate::Evaluation<'_>,
    site: &ResolvedCallSite,
    why: &str,
    ts: Option<&no_mistakes_core::codebase::ts_source::facts::TsFileFacts>,
) -> RuleFinding {
    let source = ctx.resolution.session.and_then(|session| {
        let sources = session.source_store_for_path(ctx.root);
        no_mistakes_rule_kernel::source_access::reread_source(&sources, &site.file)
    });
    let [argument, options] = ts
        .and_then(|ts| ts.module_bindings.as_deref())
        .and_then(|module| module.path_provenance.as_deref())
        .and_then(|paths| {
            paths.display_arguments(source.as_deref()?, site.offset, &site.source_callee)
        })
        .unwrap_or_default();
    let glob = super::enumerators::uses_glob_cwd(site);
    let input = if let Some(value) = argument {
        let show_options = glob
            || super::enumerators::is_import_meta_glob(site)
            || site.source_callee.ends_with(".globSync");
        match options.filter(|_| show_options) {
            Some(options) => format!("`{value}` with options `{options}`"),
            None => format!("`{value}`"),
        }
    } else if let Some(line) = source
        .as_deref()
        .and_then(|s| s.get(site.offset as usize..)?.lines().next())
    {
        let excerpt = &line[..line.floor_char_boundary(160)];
        let suffix = if excerpt.len() < line.len() { "…" } else { "" };
        format!("a directory at `{excerpt}{suffix}`")
    } else {
        "a directory".to_owned()
    };
    let fix = if glob {
        "use a literal relative pattern and pass an explicit `{ cwd: fixtureDir }` with a const fixture or owned mkdtemp directory"
    } else {
        "build a `const` fixture path or owned mkdtemp root inside the enumerating function, or supply it through every statically resolved test caller (use vi.stubEnv for env roots)"
    };
    build(
        ctx.root,
        ctx.application,
        site,
        format!(
            "unresolved root: `{}` enumerates {input}, but {why}. Fix: {fix}. As a last option, add `no-mistakes-disable-next-line {RULE_ID}` with a reason.",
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
        message: application.with_message(format!(
            "unresolved root: `{expression}` dispatches a registry that holds a scanning function, but the key is not a static string, so the scanner cannot be named. Fix: call the helper directly and pass an owned root from the caller. As a last option, add `no-mistakes-disable-next-line {RULE_ID}` with a reason."
        )),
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
        import: Some(site.source_callee.to_string()),
        target: Some(target.to_string()),
    }
}

#[path = "callers.rs"]
mod callers;
pub(super) use callers::CallerFindings;

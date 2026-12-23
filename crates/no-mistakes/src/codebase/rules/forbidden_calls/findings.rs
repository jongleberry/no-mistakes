use no_mistakes_rule_kernel::finding::RuleFinding;
use super::config::{Options, Target, UnknownArguments, UnknownCalls};
use super::RULE_ID;
use crate::codebase::dependencies::graph::{DepGraph, KnownCallTargetRef, ResolvedCallSite};
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::schema::RuleDef;
use std::collections::BTreeMap;
use std::path::Path;

pub(super) fn finding_for_site_with_arguments(
    root: &Path,
    application: &RuleDef,
    application_label: &str,
    options: &Options,
    site: &ResolvedCallSite,
    arguments: Option<&crate::codebase::ts_source::module_facts::arguments::ArgumentValues>,
    graph: Option<&DepGraph>,
) -> Option<RuleFinding> {
    let target = target_label(
        root,
        site,
        &options.targets,
        &options.unknown_calls,
        &options.unknown_arguments,
        arguments,
        graph,
    )?;
    Some(render(root, application, application_label, site, target))
}

pub(super) fn render(
    root: &Path,
    application: &RuleDef,
    application_label: &str,
    site: &ResolvedCallSite,
    target: String,
) -> RuleFinding {
    let (message, fix) = match application.message.as_deref() {
        Some(message) => (message, ""),
        None => ("forbidden call", next_step(&target)),
    };
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: relative_slash_path(root, &site.file),
        line: site.line as usize,
        message: format!("{message} ({application_label}): {target}{fix}"),
        import: Some(site.source_callee.clone()),
        target: Some(target),
    }
}
/// The rule cannot name the replacement; only a configured `message` can.
fn next_step(target: &str) -> &'static str {
    if target.starts_with("unknown") {
        "; call a statically imported function with literal arguments so the rule can check it"
    } else {
        "; use the project's replacement for it, or exclude this file in the rule if the call belongs here"
    }
}
fn target_label(
    root: &Path,
    site: &ResolvedCallSite,
    targets: &[Target],
    unknown_calls: &UnknownCalls,
    unknown_arguments: &UnknownArguments,
    arguments: Option<&crate::codebase::ts_source::module_facts::arguments::ArgumentValues>,
    graph: Option<&DepGraph>,
) -> Option<String> {
    for target in targets {
        if !target_matches(root, target, site, graph) {
            continue;
        }
        let Some(conditions) = target.arguments() else {
            return Some(describe_target(target));
        };
        match super::arguments::matches(conditions, arguments) {
            super::arguments::Match::Yes => return Some(describe_target(target)),
            super::arguments::Match::Unknown if unknown_arguments == &UnknownArguments::Finding => {
                return Some(format!("unknown arguments for {}", describe_target(target)));
            }
            _ => {}
        }
    }
    ((site.has_unknown_target() || graph.is_some_and(|g| g.opaque_external_member_call(site) || unresolved_import(g, site, targets)))
        && unknown_calls == &UnknownCalls::Finding)
        .then(|| "unknown call".to_string())
}
fn target_matches(root: &Path, selector: &Target, site: &ResolvedCallSite, graph: Option<&DepGraph>) -> bool {
    if let Target::Exact(selector) = selector {
        return site.source_callee == selector.exact;
    }
    if let Target::Terminal(selector) = selector {
        if site.has_unknown_target()
            && site
                .source_callee
                .rsplit_once('.')
                .is_some_and(|(_, terminal)| terminal == selector.terminal)
        {
            return true;
        }
    }
    site.targets().any(|candidate| match selector {
        Target::Global(selector) => matches!(candidate.target,
            KnownCallTargetRef::Global { name } if name == selector.global),
        Target::Exact(_) => false,
        Target::Terminal(selector) => terminal_name(candidate.target) == selector.terminal,
        Target::ModuleExport(selector) => module_matches(root, &selector.module_export, candidate.target, graph, &site.file),
        Target::Function(selector) => {
            let expected_file = crate::codebase::ts_resolver::normalize_path(&crate::config::resolve(root, Path::new(&selector.function.file)));
            match candidate.target {
                KnownCallTargetRef::RepositoryFunction { file, scope }
                | KnownCallTargetRef::ModuleExport { repository_target: Some((file, scope)), .. } =>
                    file == expected_file.as_path() && scope == selector.function.symbol,
                _ => false,
            }
        }
    })
}
fn module_matches(root: &Path, selector: &super::config::ModuleExportSelector, target: KnownCallTargetRef<'_>, graph: Option<&DepGraph>, importer: &Path) -> bool {
    let KnownCallTargetRef::ModuleExport { specifier, export_path, repository_target, .. } = target else {
        return false;
    };
    if selector.export != "*" && selector.export != export_path {
        return false;
    }
    let module = selector.module.as_str();
    if module == specifier {
        return true;
    }
    let file = repository_target.map(|(file, _)| file)
        .or_else(|| {
            let graph = graph?;
            let module = graph.call_module_in(importer, specifier)?;
            // The prepared export table retains value origins without a callable scope.
            Some(graph.resolve_exported_value_binding(module, export_path)
                .map_or(module, |(file, _)| file))
        });
    let Some(relative) = file.and_then(|file| file.strip_prefix(root).ok()) else {
        return false;
    };
    match module.strip_suffix("/**") {
        Some(directory) => relative.starts_with(directory),
        None => relative.extension().is_some() && relative == Path::new(module),
    }
}

// Factory-built exports retain their module even without a callable scope.
fn unresolved_import(graph: &DepGraph, site: &ResolvedCallSite, targets: &[Target]) -> bool {
    targets.iter().any(|target| matches!(target, Target::ModuleExport(_)))
        && site.targets().any(|candidate| matches!(candidate.target,
            KnownCallTargetRef::ModuleExport { specifier, repository_target: None, .. }
                if (specifier.starts_with("./") || specifier.starts_with("../"))
                    && graph.call_module_in(&site.file, specifier).is_none()))
}

fn terminal_name(target: KnownCallTargetRef<'_>) -> &str {
    match target {
        KnownCallTargetRef::Global { name } => name.rsplit('.').next().unwrap_or(name),
        KnownCallTargetRef::ModuleExport { export_path, .. } => {
            export_path.rsplit('.').next().unwrap_or(export_path)
        }
        KnownCallTargetRef::RepositoryFunction { scope, .. } => {
            scope.rsplit('/').next().unwrap_or(scope)
        }
    }
}
fn describe_target(selector: &Target) -> String {
    match selector {
        Target::Global(selector) => format!("global `{}`", selector.global),
        Target::Exact(selector) => format!("exact `{}`", selector.exact),
        Target::Terminal(selector) => format!("terminal `{}`", selector.terminal),
        Target::ModuleExport(selector) => format!(
            "module export `{}#{}`",
            selector.module_export.module, selector.module_export.export
        ),
        Target::Function(selector) => format!(
            "repository function `{}#{}`",
            selector.function.file, selector.function.symbol
        ),
    }
}

pub(super) fn finish(findings: Vec<(u32, RuleFinding)>) -> Vec<RuleFinding> {
    let mut totals = BTreeMap::new();
    for (_, finding) in &findings {
        *totals.entry(finding.clone()).or_insert(0usize) += 1;
    }
    let mut seen = BTreeMap::new();
    let mut findings = findings
        .into_iter()
        .map(|(_, mut finding)| {
            if totals.get(&finding).copied().unwrap_or_default() > 1 {
                let occurrence = seen.entry(finding.clone()).or_insert(0usize);
                *occurrence += 1;
                finding.message = format!("{} (occurrence {})", finding.message, occurrence);
            }
            finding
        })
        .collect::<Vec<_>>();
    findings.sort_by(|left, right| {
        (&left.file, left.line, &left.message, &left.target).cmp(&(
            &right.file,
            right.line,
            &right.message,
            &right.target,
        ))
    });
    findings
}

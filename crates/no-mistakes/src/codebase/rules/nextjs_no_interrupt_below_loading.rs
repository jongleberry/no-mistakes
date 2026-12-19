use super::call_policy::site_source_node;
use crate::codebase::dependencies::graph::{
    DepGraph, EdgeKind, GraphBuildPlan, KnownCallTargetRef, ResolvedCallSite,
};
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::NoMistakesConfig;
use crate::fx::FxHashSet;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "nextjs-no-interrupt-below-loading";

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    interrupt_helpers: Vec<String>,
}

pub(crate) fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    config.rule_configured(RULE_ID).then(|| GraphBuildPlan {
        calls: true,
        ..Default::default()
    })
}

fn interrupts(site: &ResolvedCallSite, options: &Options) -> bool {
    options.interrupt_helpers.contains(&site.source_callee)
        || site.targets().any(|candidate| {
            matches!(
                candidate.target,
                KnownCallTargetRef::ModuleExport {
                    specifier: "next/navigation",
                    export_path: "redirect"
                        | "permanentRedirect"
                        | "notFound"
                        | "forbidden"
                        | "unauthorized",
                    ..
                }
            )
        })
}

fn boundary<'a>(file: &Path, apps: &[PathBuf], loading: &FxHashSet<&'a Path>) -> Option<&'a Path> {
    let parent = file.parent()?;
    let start = match file.file_name()?.to_str()? {
        "page.tsx" => parent,
        // The segment layout wraps its own loading boundary.
        "layout.tsx" => parent.parent()?,
        _ => return None,
    };
    let app = apps.iter().find(|dir| parent.starts_with(dir))?;
    start
        .ancestors()
        .take_while(|dir| dir.starts_with(app))
        .find_map(|dir| loading.get(dir).copied())
}

pub(crate) fn check(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    graph: &DepGraph,
    inferred: Option<&crate::codebase::config::InferredRoots>,
) -> Result<Vec<RuleFinding>> {
    let loading: FxHashSet<_> = files
        .iter()
        .filter(|file| file.ends_with("loading.tsx"))
        .filter_map(|file| file.parent())
        .collect();
    let mut findings = Vec::new();
    let mut inferred = inferred.cloned().unwrap_or_default();
    for rule in config.rule_applications(RULE_ID) {
        let options: Options = rule.strict_rule_options()?;
        let filter = super::path_filter::RulePathFilter::new_with_inferred(
            root,
            config,
            rule,
            &mut inferred,
        )?;
        let apps: Vec<_> = super::target_roots_with_inferred(root, config, rule, &mut inferred)
            .into_iter()
            .flat_map(|dir| {
                [
                    dir.join("app"),
                    no_mistakes_invocation::RepoPath::resolve_os_path(&dir, "src/app"),
                ]
            })
            .collect();
        // Propagate once through callable identities. Merely importing a helper
        // from the same module as a redirect must not taint a route.
        let seeds: Vec<_> = graph
            .resolved_call_sites()
            .iter()
            .filter(|site| interrupts(site, &options))
            .map(site_source_node)
            .collect();
        let callers = graph.dependents_of(&seeds, None, Some(&HashSet::from([EdgeKind::Call])));
        let affected: FxHashSet<_> = seeds
            .into_iter()
            .chain(callers.into_iter().map(|entry| entry.node))
            .collect();
        for file in files {
            let Some(dir) = boundary(file, &apps, &loading) else {
                continue;
            };
            if !filter.is_match(file) {
                continue;
            }
            let boundary = relative_slash_path(root, &dir.join("loading.tsx"));
            // Only the default export renders here. Other exports (for
            // example server actions) may interrupt on a separate request.
            let entries = graph
                .resolve_exported_callable_root(file, "default")
                .unwrap_or_default();
            for site in graph.call_sites_in_file(file) {
                if !entries.contains(&site_source_node(site)) {
                    continue;
                }
                if !interrupts(site, &options)
                    && !site
                        .targets()
                        .any(|target| target.node.is_some_and(|node| affected.contains(node)))
                {
                    continue;
                }
                let message = rule.message.as_deref().unwrap_or(
                    "Navigation can interrupt after streaming starts, leaving status 200. Move the check above the loading boundary or move the boundary below it.",
                );
                findings.push(RuleFinding {
                    rule: RULE_ID.into(),
                    file: relative_slash_path(root, file),
                    line: site.line as usize,
                    message: format!("{message} ({} below {boundary})", site.source_callee),
                    import: Some(site.source_callee.clone()),
                    target: Some(boundary.clone()),
                    causes: Vec::new(),
                    uncovered_lines: Vec::new(),
                });
            }
        }
    }
    super::sort_findings(&mut findings);
    Ok(findings)
}

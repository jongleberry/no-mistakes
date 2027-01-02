//! One configured application of the rule.
use super::helpers::{self, edge_kind_str, effective_allowed_edges, repro_command};
use super::options::Options;
use super::shared::{self, ApplicationScope};
use super::{first_import, selectors, supplemental, undecided, RULE_ID};
use anyhow::Result;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, NodeId};
use no_mistakes_core::codebase::rules::allow_audit::MissingFiles;
use no_mistakes_core::codebase::rules::config_diagnostic::ConfigAnchor;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

mod batches;
use batches::Output;

pub(super) fn application_diagnostics(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &no_mistakes_core::config::v2::schema::RuleDef,
    opts: &Options,
    graph: &DepGraph,
    scope: ApplicationScope<'_>,
) -> Result<(
    AnalysisDiagnostics,
    Vec<no_mistakes_core::codebase::dotnet::DotnetSolutionDiagnostic>,
)> {
    let anchor = ConfigAnchor::resolve(root, config, scope.sources, rule);
    let failed = |findings| AnalysisDiagnostics {
        findings,
        ..Default::default()
    };
    let (module_matcher, file_matcher) = match helpers::config_matchers(&anchor, opts) {
        Ok(matchers) => matchers,
        Err(findings) => return Ok((failed(findings), Vec::new())),
    };
    let selectors = match selectors::Selectors::new(root, &anchor, opts) {
        Ok(selectors) => selectors,
        Err(finding) => return Ok((failed(vec![*finding]), Vec::new())),
    };
    let allowed = effective_allowed_edges(opts);
    let mut inferred = scope.inferred_roots.cloned().unwrap_or_default();
    let source_filter =
        no_mistakes_core::codebase::rules::path_filter::RulePathFilter::new_with_inferred(
            root,
            config,
            rule,
            &mut inferred,
        )?;
    let gaps = undecided::gaps_by_source(graph, allowed.as_ref());
    let deps = |path: &Path| {
        let node = [NodeId::file(path)];
        match scope.file_universe {
            Some(universe) => {
                graph.deps_of_in_file_universe(&node, None, allowed.as_ref(), universe)
            }
            None => graph.deps_of(&node, None, allowed.as_ref()),
        }
    };

    let roots: Vec<_> = selectors
        .select(graph, scope.file_universe)
        .into_iter()
        .filter(|(path, _)| source_filter.is_match(path))
        .collect();
    let Output {
        mut findings,
        mut uncertain,
        mut undecided_use,
        reached_files,
    } = batches::collect(&roots, &gaps, |batch| {
        let mut output = Output::default();
        // Roots share undecided targets, so what lies behind one is walked once.
        let walked = std::cell::RefCell::new(no_mistakes_core::fx::fx_map());
        let behind = |path: &Path| -> std::rc::Rc<[_]> {
            let mut walked = walked.borrow_mut();
            let entry = walked.entry(path.to_path_buf());
            std::rc::Rc::clone(entry.or_insert_with(|| deps(path).into()))
        };

        let mut first_import = first_import::FirstImport::new(graph, scope.facts, allowed.as_ref());
        for (resolved_path, root_str) in batch {
            output.reached_files.insert(resolved_path.clone());
            let file = no_mistakes_invocation::RepoPath::slash_portable_display(
                resolved_path.strip_prefix(root).unwrap_or(resolved_path),
            );
            let entries = deps(resolved_path);
            let forbidden = undecided::Forbidden {
                root,
                origin: resolved_path,
                module_matcher: module_matcher.as_ref(),
                file_matcher: file_matcher.as_ref(),
                selectors: &selectors,
            };
            for entry in &entries {
                if let Some(path) = entry.node.as_file() {
                    output.reached_files.insert(path.to_path_buf());
                }
                let Some(matched_via) = forbidden.matched_via(&entry.node, &entry.via) else {
                    continue;
                };
                let target_name = no_mistakes_invocation::RepoPath::slash_portable_display(
                    Path::new(&entry.node.display_name(root)),
                );
                let via: Vec<String> = matched_via.iter().map(edge_kind_str).collect();
                let kind = match &entry.node {
                    NodeId::Module(_) => "module",
                    _ => "file",
                };
                let repro = repro_command(&file, &target_name, &entry.node, &opts.relationships);
                output.findings.push(RuleFinding {
                    causes: Vec::new(),
                    uncovered_lines: Vec::new(),
                    rule: RULE_ID.to_string(),
                    file: file.clone(),
                    line: 1,
                    message: format!(
                        "{root_str} reaches forbidden {kind} '{target_name}' via {}{}. \
                         Reproduce: {repro}",
                        via.join(","),
                        first_import.describe(resolved_path, &entry.node),
                    ),
                    import: Some(via.join(",")),
                    target: Some(target_name),
                });
            }
            supplemental::collect_supplemental_findings(
                graph,
                &entries,
                &supplemental::OriginSupplementalContext {
                    root,
                    resolved_path,
                    root_str,
                    file: &file,
                    allowed: allowed.as_ref(),
                    module_matcher: module_matcher.as_ref(),
                    file_matcher: file_matcher.as_ref(),
                    selectors: &selectors,
                },
                &mut first_import,
                &mut output.findings,
            );
            let walk = undecided::Walk {
                gaps: &gaps,
                deps: &behind,
                root_str,
                file: &file,
            };
            let (unread, leads_to_forbidden) = undecided::findings(&walk, &forbidden, &entries);
            output.uncertain.extend(unread);
            output.undecided_use |= leads_to_forbidden;
        }

        output
    });
    let checked: Vec<_> = roots.into_iter().map(|(path, _)| path).collect();
    let component_gaps = helpers::component_gaps(root, graph, &reached_files, allowed.as_ref());
    undecided_use |= !component_gaps.is_empty();
    uncertain.extend(component_gaps);
    let app_dotnet_diags =
        shared::application_dotnet_diagnostics(graph, &reached_files, allowed.as_ref());
    let missing = MissingFiles::new_with_inferred(root, config, rule, scope.sources, &inferred);
    findings.extend(selectors.audit(
        (&anchor, config, rule),
        opts,
        graph,
        scope.sources,
        scope.file_universe,
        (
            &checked,
            missing.as_ref(),
            undecided_use
                || !app_dotnet_diags.is_empty()
                || shared::may_read_unknown_resource(graph, &reached_files)
                || helpers::reaches_unread_markdown(
                    allowed.as_ref(),
                    scope.sources,
                    &reached_files,
                ),
        ),
    ));
    // Without the rule's `message`: these say which file and name are undecided.
    let policy = config.effective_rule_analysis(rule)?.unanalyzable;
    let mut diagnostics = no_mistakes_rule_kernel::file_diagnostics::route_application(
        policy,
        None,
        uncertain,
        |_| true,
    );
    diagnostics.findings.extend(findings);
    Ok((diagnostics, app_dotnet_diags))
}

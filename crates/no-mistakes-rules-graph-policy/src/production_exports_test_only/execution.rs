use super::{
    config, extends, finding, forwarded, nextjs, prerequisites, runtime_reachability,
    script_entries, selector_advisories, traversal, uncertain, used_in_file, AnalysisDiagnostics,
    CheckFactMap, DepGraph, ExportKind, IntoParallelRefIterator, NoMistakesConfig,
    ParallelIterator, Path, Result, RulePathFilter, TsFactLookup, RULE_ID,
};

pub fn check_with_graph_and_session(
    root: &Path,
    config: &NoMistakesConfig,
    graph: &DepGraph,
    facts: &CheckFactMap,
    session: Option<&no_mistakes_core::codebase::analysis_session::AnalysisSession>,
) -> Result<AnalysisDiagnostics> {
    if !prerequisites::complete_value_flow(facts, session)? {
        return Ok(AnalysisDiagnostics::default());
    }
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(root);
    let mut diagnostics = AnalysisDiagnostics::default();
    let mut baseline_selectors = AnalysisDiagnostics::default();
    let mut compressed_selectors = AnalysisDiagnostics::default();
    let gaps = traversal::incomplete_sources(graph, facts);
    let incomplete = gaps.rows;
    prerequisites::record_incomplete(&incomplete, facts, session)?;
    for application in config.rule_applications(RULE_ID) {
        let mut chunk = AnalysisDiagnostics::default();
        let result = (|| -> Result<()> {
            let options = config::Selection::new(&root, application)?;
            let platform_exports = options.platform_consumed_exports(graph);
            let filter = RulePathFilter::new(&root, config, application)?;
            let policy = config.effective_rule_analysis(application)?.unanalyzable;
            let files = facts.graph_file_universe();
            let entries = script_entries::ScriptEntries::collect(&root, files);
            let nextjs_roots = nextjs::project_roots(&root, config);
            let bases = extends::ProductionBases::collect(graph, |path| options.production(path));
            let reachability = runtime_reachability::ProductionReachability::collect(
                graph,
                facts,
                |path| options.production(path),
                &incomplete,
            );
            let loads = super::test_loads::TestLoads::collect(facts, &options);
            for (index, (file, line, reason)) in incomplete.iter().enumerate() {
                if runtime_reachability::is_runtime_resolved_unknown(reason)
                    && !reachability.reports(file, reason)
                {
                    continue;
                }
                let reason = options.gap_reason(gaps.modules.get(&index), reason);
                chunk.unanalyzable(policy, uncertain(&root, application, file, *line, &reason));
            }
            let chunks: Vec<_> = files
                .par_iter()
                .filter(|file| {
                    no_mistakes_core::codebase::dependencies::extract::is_indexable(file)
                        && options.production(file)
                        && filter.is_match(file)
                })
                .map(|file| {
                    let mut chunk = AnalysisDiagnostics::default();
                    let Some(ts) = facts.get_ts_facts(file) else {
                        return (chunk, selector_advisories::SelectorAdvisories::default());
                    };
                    let Some(symbols) = ts
                        .symbols
                        .as_ref()
                        .filter(|_| ts.parse_error.is_none() && ts.operational_error.is_none())
                    else {
                        return (chunk, selector_advisories::SelectorAdvisories::default());
                    };
                    let local_uses = options
                        .ignore_exports_used_in_file
                        .then(|| used_in_file::exports(ts));
                    let mut functions = std::collections::BTreeSet::new();
                    let mut selectors = selector_advisories::SelectorAdvisories::default();
                    for export in &symbols.exports {
                        if forwarded(symbols, export) {
                            continue;
                        }
                        let name = if matches!(export.kind, ExportKind::Default) {
                            "default"
                        } else {
                            &export.name
                        };
                        if matches!(export.kind, ExportKind::Function | ExportKind::Default)
                            && !functions.insert(name)
                        {
                            continue;
                        }
                        if platform_exports.contains(
                            &no_mistakes_core::codebase::dependencies::graph::NodeId::symbol(
                                file, name,
                            ),
                        ) || local_uses.as_ref().is_some_and(|uses| uses.contains(name))
                        {
                            continue;
                        }
                        if entries.exempts(file, nextjs::consumed_export(file, &nextjs_roots, name))
                        {
                            continue;
                        }
                        let alias = traversal::namespace::paired_alias(symbols, export).then_some(facts);
                        let mut consumers = traversal::consumers(graph, file, name, alias);
                        let kind = if export.separate_from_type_import(symbols) {
                            &ExportKind::Function
                        } else {
                            &export.kind
                        };
                        let undetermined = consumers.settle(kind, |file| options.test(file));
                        let exposed = consumers.exposed.iter();
                        let globs = exposed.flat_map(|export| graph.glob_readers(export));
                        if consumers.files.iter().chain(globs).any(|file| !options.test(file)) {
                            continue;
                        }
                        if bases.extends_class(ts, file, export) {
                            continue;
                        }
                        loads.settle(graph, &mut consumers);
                        if !consumers.unknown.is_empty() {
                            selectors.insert(graph, file, name, &export.name, &consumers.unknown);
                        } else if let Some(path) = consumers.ambiguous.first() {
                            let reason = format!("cannot distinguish type and value uses of `{name}` because the selector does not identify a unique named import");
                            chunk.unanalyzable(policy, uncertain(&root, application, path, 1, &reason));
                        } else if !undetermined.is_empty() {
                            let (importer, line, reason) = selector_advisories::undetermined(
                                &root,
                                graph,
                                &undetermined,
                                &export.name,
                            );
                            chunk.unanalyzable(
                                policy,
                                uncertain(&root, application, &importer, line, &reason),
                            );
                        } else if !consumers.files.is_empty()
                            && consumers.files.iter().all(|file| options.test(file))
                        {
                            let found = finding(&root, application, file, export);
                            let exposed = &consumers.exposed;
                            match reachability.unread_glob(graph, exposed, &export.kind) {
                                Some(unread) => {
                                    let reason = super::unread_glob_reason(&root, unread, name);
                                    let row =
                                        uncertain(&root, application, file, found.line, &reason);
                                    chunk.unanalyzable(policy, row);
                                }
                                None => chunk.findings.push(found),
                            }
                        }
                    }
                    (chunk, selectors)
                })
                .collect();
            let mut selectors = selector_advisories::SelectorAdvisories::default();
            for (completed, groups) in chunks {
                chunk.append(completed);
                selectors.append(groups);
            }
            let (baseline, compressed) = selectors
                .finish(&root)
                .findings(|file, line, reason| uncertain(&root, application, file, line, reason));
            for finding in baseline {
                baseline_selectors.unanalyzable(policy, finding);
            }
            for finding in compressed {
                compressed_selectors.unanalyzable(policy, finding);
            }
            let native_diagnostics = super::native::check(super::native::NativeCheckInput {
                root: &root,
                config,
                application,
                options: &options,
                filter: &filter,
                policy,
                files,
                session,
            })?;
            chunk.append(native_diagnostics);
            Ok(())
        })();
        if let Some(session) = session {
            session.capture_check_result(RULE_ID, result)?;
        } else {
            result?;
        }
        diagnostics.append(chunk);
    }
    diagnostics.append(selector_advisories::choose(
        &root,
        session,
        baseline_selectors,
        compressed_selectors,
    ));
    no_mistakes_rule_kernel::finding::sort_findings(&mut diagnostics.findings);
    no_mistakes_rule_kernel::finding::sort_findings(&mut diagnostics.advisories);
    Ok(diagnostics)
}

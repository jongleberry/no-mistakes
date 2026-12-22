use super::paths::{relative_path, route_globset_for_rule, ExcludeMatcher};
use super::{Path, NoMistakesConfig, FileFacts, Result, RULE_ID, Options, relative_slash_path, client_findings_for_file};
use rayon::prelude::*;
use std::{collections::HashSet, path::PathBuf};

pub(super) struct CheckContext<'a> {
    pub owners: &'a std::collections::HashMap<PathBuf, crate::codebase::dotnet::ProjectOwner>,
    pub session: Option<&'a crate::codebase::analysis_session::AnalysisSession>,
    pub root: &'a Path,
    pub config: &'a NoMistakesConfig,
    pub sources: &'a crate::codebase::ts_source::SourceStore,
    pub inferred_roots: Option<&'a crate::codebase::config::InferredRoots>,
    pub defer_suppression: bool,
}

pub(super) fn check_items<T>(
    context: CheckContext<'_>,
    items: &[T],
    path_for: impl Fn(&T) -> &Path + Sync,
    facts_for: impl Fn(&T) -> (&FileFacts, Option<&str>) + Sync,
) -> Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics>
where
    T: Sync,
{
    let mvc_projects: HashSet<_> = items.iter()
        .filter(|item| facts_for(item).0.global_mvc_import)
        .filter_map(|item| context.owners.get(path_for(item)).map(|owner| &owner.path))
        .collect();
    let CheckContext {
        owners,
        session,
        root,
        config,
        sources,
        inferred_roots,
        defer_suppression,
    } = context;
    let mut diagnostics = no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics::default();
    let mut inferred_roots = inferred_roots.cloned().unwrap_or_default();
    for rule in config.rule_applications(RULE_ID) {
        let mut findings = Vec::new();
        let opts: Options = rule.try_rule_options()?;
        let exclude_matcher = ExcludeMatcher::new(&opts.excludes);
        let filter = super::super::path_filter::RulePathFilter::new_with_inferred(
            root,
            config,
            rule,
            &mut inferred_roots,
        );
        let filter = filter?;
        let Some(route_globset) = route_globset_for_rule(config, rule) else {
            continue;
        };
        let route_dirs: HashSet<PathBuf> = items
            .par_iter()
            .filter_map(|item| {
                let path = path_for(item);
                (route_globset.is_match(relative_path(root, path))
                    && !exclude_matcher.is_match(root, path)
                    && filter.is_match(path))
                .then(|| {
                    let facts = facts_for(item).0;
                    (facts.has_server_route_shape || (facts.needs_mvc_import
                        && owners.get(path).is_some_and(|owner| owner.imports_mvc || mvc_projects.contains(&owner.path))))
                        .then(|| path.parent().map(Path::to_path_buf))
                        .flatten()
                })
                .flatten()
            })
            .collect();
        for item in items {
            let path = path_for(item);
            if !exclude_matcher.is_match(root, path)
                && filter.is_match(path)
                && (route_globset.is_match(relative_path(root, path))
                    || path.ancestors().any(|dir| route_dirs.contains(dir)))
            {
                if let Some(session) = session {
                    session.register_check_demand(RULE_ID, [path.to_path_buf()]);
                    if let Some(error) = facts_for(item).1 {
                        session.record_check_source_failure(path, error);
                    }
                }
                if let Some(error) = facts_for(item).1 {
                    let finding = match sources.read_path(path) {
                        Err(read_error) => super::super::source_access::read_failure(
                            root,
                            path,
                            RULE_ID,
                            &read_error,
                        ),
                        Ok(_) if let Some(line) = facts_for(item).0.unresolved_receiver_line => {
                            no_mistakes_rule_kernel::finding::RuleFinding {
                                rule: RULE_ID.to_owned(),
                                file: relative_slash_path(root, path),
                                line,
                                message: format!("cannot verify {RULE_ID}: {error}. Declare the receiver's type in this file."),
                                target: Some("unanalyzable".to_owned()),
                                import: None,
                                causes: Vec::new(),
                                uncovered_lines: Vec::new(),
                            }
                        }
                        Ok(_) => {
                            let relative = relative_slash_path(root, path);
                            let error = error.replace(&path.display().to_string(), &relative);
                            super::super::source_access::unanalyzable_source(
                                root, path, RULE_ID, error,
                            )
                        }
                    };
                    findings.push(finding);
                }
            }
        }
        findings.extend(
            items
                .par_iter()
                .filter(|item| {
                    let path = path_for(item);
                    !exclude_matcher.is_match(root, path)
                        && filter.is_match(path)
                        && path.ancestors().any(|dir| route_dirs.contains(dir))
                })
                .flat_map(|item| {
                    let path = path_for(item);
                    if !defer_suppression && facts_for(item).0.disabled {
                        return Vec::new();
                    }
                    client_findings_for_file(root, path, facts_for(item).0)
                })
                .collect::<Vec<_>>(),
        );
        diagnostics.append(super::super::file_diagnostics::application(
            root,
            sources,
            config,
            rule,
            findings,
            defer_suppression,
            super::super::file_diagnostics::InputUncertainty::ReadOrParse,
        )?);
    }
    Ok(super::super::file_diagnostics::sorted(diagnostics))
}

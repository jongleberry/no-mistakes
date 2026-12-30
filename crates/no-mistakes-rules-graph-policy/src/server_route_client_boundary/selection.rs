use super::paths::RouteScope;
use super::{
    client_findings_for_file, relative_slash_path, FileFacts, NoMistakesConfig, Path, Result,
    RULE_ID,
};
use rayon::prelude::*;
use std::{collections::HashSet, path::PathBuf};

pub(super) struct CheckContext<'a> {
    pub owners:
        &'a std::collections::HashMap<PathBuf, no_mistakes_core::codebase::dotnet::ProjectOwner>,
    pub session: Option<&'a no_mistakes_core::codebase::analysis_session::AnalysisSession>,
    pub root: &'a Path,
    pub config: &'a NoMistakesConfig,
    pub sources: &'a no_mistakes_core::codebase::ts_source::SourceStore,
    pub inferred_roots: Option<&'a no_mistakes_core::codebase::config::InferredRoots>,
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
    let mvc_projects: HashSet<_> = items
        .iter()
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
    let imports_mvc = |path: &Path| {
        owners
            .get(path)
            .is_some_and(|owner| owner.imports_mvc || mvc_projects.contains(&owner.path))
    };
    let mut diagnostics = no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics::default();
    let mut inferred_roots = inferred_roots.cloned().unwrap_or_default();
    for rule in config.rule_applications(RULE_ID) {
        let mut findings = Vec::new();
        let Some(scope) = RouteScope::new(root, config, rule, &mut inferred_roots)? else {
            continue;
        };
        let mut dirs = RouteDirs::default();
        for item in items {
            let path = path_for(item);
            if !scope.is_route(path) {
                continue;
            }
            dirs.record(path, facts_for(item).0, imports_mvc);
        }
        for item in items {
            let path = path_for(item);
            if scope.allows(path)
                && (scope.matches_glob(path) || dirs.known(path) || dirs.possible(path))
            {
                let (facts, error) = facts_for(item);
                if let Some(session) = session {
                    session.register_check_demand(RULE_ID, [path.to_path_buf()]);
                }
                let mut unresolved = |line, reason: &str, advice: &str| {
                    findings.push(no_mistakes_rule_kernel::finding::RuleFinding {
                        rule: RULE_ID.to_owned(),
                        file: relative_slash_path(root, path),
                        line,
                        message: format!("cannot verify {RULE_ID}: {reason}. {advice}"),
                        target: Some("unanalyzable".to_owned()),
                        import: None,
                        causes: Vec::new(),
                        uncovered_lines: Vec::new(),
                    });
                };
                if dirs.only_possible(path) {
                    for &line in &facts.client_call_lines {
                        unresolved(
                            line,
                            &format!("HTTP client at line {line} in a possible route folder"),
                            "Give the router an explicit type or qualify the route attribute. Move HTTP requests outside route folders.",
                        );
                    }
                }
                if !facts.mvc_attribute_lines.is_empty() && !imports_mvc(path) {
                    for &line in &facts.mvc_attribute_lines {
                        unresolved(
                            line,
                            &format!("unresolved C# route attribute at line {line}"),
                            "Qualify the attribute or import its MVC namespace.",
                        );
                    }
                }
                for (line, reason) in &facts.unresolved_receivers {
                    unresolved(*line, reason, "Bind the receiver to a local with an explicit type. Move HTTP requests outside route folders.");
                }
                if let Some(error) = error.filter(|_| facts.unresolved_receivers.is_empty()) {
                    if let Some(session) = session {
                        session.record_check_source_failure(path, error);
                    }
                    let finding = match sources.read_path(path) {
                        Err(read_error) => {
                            no_mistakes_core::codebase::rules::source_access::read_failure(
                                root,
                                path,
                                RULE_ID,
                                &read_error,
                            )
                        }
                        Ok(_) => {
                            let relative = relative_slash_path(root, path);
                            let error = error.replace(&path.display().to_string(), &relative);
                            no_mistakes_rule_kernel::source_access::unanalyzable_source(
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
                    scope.allows(path) && dirs.known(path)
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
        diagnostics.append(
            no_mistakes_core::codebase::rules::file_diagnostics::application(
                root,
                sources,
                config,
                rule,
                findings,
                defer_suppression,
                no_mistakes_core::codebase::rules::file_diagnostics::InputUncertainty::ReadOrParse,
            )?,
        );
    }
    Ok(no_mistakes_core::codebase::rules::file_diagnostics::sorted(
        diagnostics,
    ))
}

#[derive(Default)]
struct RouteDirs {
    confirmed: HashSet<PathBuf>,
    possible: HashSet<PathBuf>,
}

impl RouteDirs {
    fn record(&mut self, path: &Path, facts: &FileFacts, imports_mvc: impl Fn(&Path) -> bool) {
        let Some(dir) = path.parent() else { return };
        if facts.has_server_route_shape
            || (!facts.mvc_attribute_lines.is_empty() && imports_mvc(path))
        {
            self.confirmed.insert(dir.to_path_buf());
        } else if facts.unresolved_route || !facts.mvc_attribute_lines.is_empty() {
            self.possible.insert(dir.to_path_buf());
        }
    }

    fn known(&self, path: &Path) -> bool {
        path.ancestors().any(|dir| self.confirmed.contains(dir))
    }

    fn possible(&self, path: &Path) -> bool {
        !self.possible.is_empty() && path.ancestors().any(|dir| self.possible.contains(dir))
    }

    fn only_possible(&self, path: &Path) -> bool {
        self.possible(path) && !self.known(path)
    }
}

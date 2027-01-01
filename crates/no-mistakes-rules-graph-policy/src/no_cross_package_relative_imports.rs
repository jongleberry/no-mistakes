use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::check_outcome::CheckInputFailure;
use no_mistakes_core::codebase::dependencies::extract::{is_indexable, ImportKind};
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, TsFactLookup};
use no_mistakes_core::codebase::rules::{
    allow_audit::ExceptionAudit, selected_files::coverage_scope, selected_rule_files,
    sort_findings, source_store_for_files,
};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::codebase::workspace_resolution::IndexedWorkspaceMap;
use no_mistakes_core::config::v2::{NoMistakesConfig, Unanalyzable};
use no_mistakes_rule_kernel::allow_usage::AllowUsage;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use rayon::prelude::*;
use std::path::Path;

mod boundary;
mod options;
mod vitest;
use boundary::{check_resolved_or_relative_target, is_relative, unanalyzable, SpecifierCheck};
use options::PackagePair;

pub use options::{accept_declared_options, validate as validate_options};

pub const RULE_ID: &str = "no-cross-package-relative-imports";
const FIX: &str = "Use a declared package import through the target package's public exports instead of a relative path across the workspace package boundary.";

pub fn check(
    root: &Path,
    config: &NoMistakesConfig,
    shared: &CheckFactMap,
    graph: &DepGraph,
    workspace: &IndexedWorkspaceMap,
    session: &AnalysisSession,
) -> Result<AnalysisDiagnostics> {
    let inputs = Inputs {
        root,
        shared,
        graph,
        workspace,
    };
    let sources = session
        .existing_sources_for(root)
        .unwrap_or_else(|| source_store_for_files(shared.graph_file_universe()));
    let mut diagnostics = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        let allow = options::compile(rule, workspace)?;
        let selectors: Vec<_> = allow.iter().map(|p| p.selector.clone()).collect();
        let audit = ExceptionAudit::new(root, config, rule, &sources, "allow", &selectors);
        let policy = config.effective_rule_analysis(rule)?.unanalyzable;
        let files = selected_rule_files(root, config, rule, shared.graph_file_universe())?;
        let message = rule.with_message(FIX.to_owned());
        let results: Vec<_> = files
            .par_iter()
            .filter(|file| is_indexable(file))
            .map(|file| {
                let uncertain = std::cell::Cell::new(false);
                let result = inputs.check_file(
                    file,
                    &message,
                    (&allow, &audit.audit.usage),
                    policy,
                    &uncertain,
                );
                if result.is_ok() && !uncertain.get() {
                    audit.checked(file);
                }
                result
            })
            .collect();
        for result in results {
            if let Some(mut output) = session.capture_check_result(RULE_ID, result)? {
                for finding in output.findings.iter_mut().chain(&mut output.advisories) {
                    if finding.target.is_none() {
                        finding.message = rule.with_message(std::mem::take(&mut finding.message));
                    }
                }
                diagnostics.append(output);
            }
        }
        diagnostics.findings.extend(audit.finish_scoped(
            &sources,
            || coverage_scope(root, config, rule, &sources),
            || session.visible_paths(root).git_index_paths_for(root),
            is_indexable,
            |index, path| {
                workspace
                    .nearest_package(path)
                    .is_some_and(|owner| allow[index].importer.is_match(&owner.name))
            },
        )?);
    }
    sort_findings(&mut diagnostics.findings);
    sort_findings(&mut diagnostics.advisories);
    Ok(diagnostics)
}

struct Inputs<'a> {
    root: &'a Path,
    shared: &'a CheckFactMap,
    graph: &'a DepGraph,
    workspace: &'a IndexedWorkspaceMap,
}

impl Inputs<'_> {
    fn check_file(
        &self,
        file: &Path,
        message: &str,
        (allow, usage): (&[PackagePair], &AllowUsage),
        policy: Unanalyzable,
        uncertain: &std::cell::Cell<bool>,
    ) -> Result<AnalysisDiagnostics> {
        let Some(owner) = self.workspace.nearest_package(file) else {
            return Ok(AnalysisDiagnostics::default());
        };
        let relative_file = relative_slash_path(self.root, file);
        let source_failure = |error: &str| {
            CheckInputFailure::source(&relative_file, format!("Unanalyzable source: {error}"))
        };
        let facts = self
            .shared
            .get_ts_facts(file)
            .ok_or_else(|| source_failure("prepared import facts are missing"))?;
        if let Some(error) = facts
            .parse_error
            .as_deref()
            .or(facts.operational_error.as_deref())
        {
            return Err(source_failure(error).into());
        }
        let ctx = SpecifierCheck {
            file,
            relative_file: &relative_file,
            owner,
            message,
            allow,
            usage,
            uncertain,
            policy,
        };
        let mut diagnostics = AnalysisDiagnostics::default();
        for (import, source) in facts
            .imports_with_source()
            .filter(|(import, _)| import.kind != ImportKind::RequireResolve)
            .filter(|(import, _)| import.computed || is_relative(&import.specifier))
        {
            self.check_specifier(
                &ctx,
                import.line,
                (source, &import.specifier),
                import.computed,
                &mut diagnostics,
            );
        }
        // An `import.meta.glob` alias no tsconfig path names cannot be placed in a package.
        for (alias, line) in self.graph.unresolved_glob_aliases(file) {
            self.check_specifier(&ctx, *line, (alias, alias), true, &mut diagnostics);
        }
        self.record_vitest_calls(&ctx, facts, &mut diagnostics);
        Ok(diagnostics)
    }

    pub(super) fn check_specifier(
        &self,
        ctx: &SpecifierCheck<'_>,
        line: u32,
        (source, resolution): (&str, &str),
        computed: bool,
        diagnostics: &mut AnalysisDiagnostics,
    ) {
        if computed {
            ctx.uncertain.set(true);
            diagnostics.unanalyzable(
                ctx.policy,
                unanalyzable(
                    ctx.relative_file,
                    line,
                    source,
                    "the specifier is computed. Use a literal import specifier.",
                ),
            );
            return;
        }
        check_resolved_or_relative_target(
            self.root,
            self.workspace,
            ctx,
            line,
            (source, resolution),
            self.graph.import_target(ctx.file, resolution),
            diagnostics,
        );
    }
}

#[cfg(test)]
mod tests;

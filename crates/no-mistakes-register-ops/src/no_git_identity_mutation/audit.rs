use super::{
    build_exclude_globset, build_patterns, check_source, has_shell_shebang, is_managed_runner_only,
    relative_slash_path, Glob, GlobSet, Options, Path, PathBuf, Result, RULE_ID,
};
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::rules::{
    self as core_rules,
    allow_audit::{AllowAudit, CheckedScope},
};
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::NoMistakesConfig;
use rayon::prelude::*;

#[doc(hidden)]
pub fn diagnostics_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    defer_suppression: bool,
) -> Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics> {
    core_rules::source_access::collect_parallel_diagnostics(config, RULE_ID, |rule| {
        let opts: Options = rule.try_rule_options()?;
        let files =
            core_rules::selected_rule_files_with_sources(root, config, rule, all_files, sources)?;
        let audit = AllowAudit::new_files(
            root,
            config,
            rule,
            Some(sources),
            "conditionallyAllowedWorkflows",
            opts.conditionally_allowed_workflows.len(),
        );
        let exclusions = build_exclude_globset(&opts.exclude_paths);
        let conditional: Vec<_> = opts
            .conditionally_allowed_workflows
            .iter()
            .map(|pattern| Glob::new(pattern).ok().map(|glob| glob.compile_matcher()))
            .collect();
        let patterns = build_patterns();
        let checked = dashmap::DashSet::new();
        let mut findings: Vec<_> = files
            .par_iter()
            .flat_map(|path| {
                let rel = relative_slash_path(root, path);
                if exclusions.is_match(&rel) {
                    return Vec::new();
                }
                let content = match core_rules::source_access::read_selected_source(
                    root, path, RULE_ID, sources, session,
                ) {
                    Ok(content) => content,
                    Err(finding) => return vec![*finding],
                };
                let ext = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
                if !matches!(ext, "sh" | "bash" | "zsh" | "fish" | "yml" | "yaml")
                    && !has_shell_shebang(&content)
                {
                    return Vec::new();
                }
                if !opts.conditionally_allowed_workflows.is_empty() {
                    checked.insert(path.clone());
                }
                let raw = check_source(
                    path,
                    root,
                    &exclusions,
                    &GlobSet::empty(),
                    &patterns,
                    &content,
                );
                if !raw.is_empty()
                    && is_managed_runner_only(&content)
                    && audit.usage.suppress(conditional.iter().map(|matcher| {
                        matcher
                            .as_ref()
                            .is_some_and(|matcher| matcher.is_match(&rel))
                    }))
                {
                    return Vec::new();
                }
                raw
            })
            .collect();
        let checked: Vec<_> = checked.iter().map(|path| path.key().clone()).collect();
        let scope = CheckedScope::new(root, Some(sources), &checked);
        findings.extend(audit.finish_files(
            |index| scope.glob(&opts.conditionally_allowed_workflows[index]),
            |index| {
                let file = &opts.conditionally_allowed_workflows[index];
                let path = no_mistakes_core::codebase::ts_resolver::normalize_path(
                    &no_mistakes_core::config::resolve(root, Path::new(file)),
                );
                let rel = relative_slash_path(root, &path);
                if exclusions.is_match(&rel) {
                    String::new()
                } else {
                    file.clone()
                }
            },
            |index| opts.conditionally_allowed_workflows[index].clone(),
        ));
        core_rules::file_diagnostics::unprefixed_read_application(
            root,
            sources,
            config,
            rule,
            findings,
            defer_suppression,
        )
    })
}

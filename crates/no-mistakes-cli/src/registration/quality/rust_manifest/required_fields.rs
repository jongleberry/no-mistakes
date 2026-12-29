use anyhow::Result;
use no_mistakes_core::codebase::rules::allow_audit::{self, ExceptionAudit};
use no_mistakes_core::codebase::rules::{
    path_filter, selected_files, sort_findings, suppress_rule_findings_with_sources,
};
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rules_quality::package_json_required_fields::{Options, RULE_ID};
use std::path::{Path, PathBuf};

mod scan;

pub(crate) fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut diagnostics = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        let opts: Options = rule.try_rule_options()?;
        let (in_scope, _) =
            selected_files::rule_scope_files_with_roots(root, config, rule, all_files);
        let manifests = path_filter::filter_rule_files(root, config, rule, &in_scope)?;
        let policy = config.effective_rule_analysis(rule)?.unanalyzable;
        let audit = ExceptionAudit::new(
            root,
            config,
            rule,
            sources,
            "unscopedNameExceptions",
            &opts.unscoped_name_exceptions,
        );
        let mut findings = scan::scan(root, &opts, &manifests, &in_scope, sources, Some(&audit));
        findings.extend(audit.finish(sources, |path| {
            path.file_name().is_some_and(|name| name == "package.json")
        }));
        if !defer_suppression {
            suppress_rule_findings_with_sources(root, &mut findings, sources);
        }
        for mut finding in findings {
            if finding.rule == allow_audit::RULE_ID {
                diagnostics.findings.push(finding);
                continue;
            }
            if let Some(message) = &rule.message {
                finding.message = with_message(Some(message), std::mem::take(&mut finding.message));
            }
            if finding.target.as_deref() == Some("unanalyzable") {
                diagnostics.unanalyzable(policy, finding);
            } else {
                diagnostics.findings.push(finding);
            }
        }
    }
    sort_findings(&mut diagnostics.findings);
    sort_findings(&mut diagnostics.advisories);
    Ok(diagnostics)
}

fn pkg_rel(root: &Path, path: &Path) -> String {
    relative_slash_path(root, path)
}

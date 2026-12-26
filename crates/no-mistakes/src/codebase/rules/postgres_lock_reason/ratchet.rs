use super::{findings::FileOutcome, AnalysisDiagnostics};
use crate::codebase::rules::RuleFinding;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_postgres_rules::lock_reason::ratchet::{evaluate, keep_one_per_lock};
use no_mistakes_rule_kernel::suppression::SuppressionTarget;
use std::path::Path;

pub(super) fn apply(
    root: &Path,
    config: &NoMistakesConfig,
    sources: &SourceStore,
    rule: &RuleDef,
    ceiling: Option<usize>,
    out: &mut FileOutcome,
    diagnostics: &mut AnalysisDiagnostics,
) -> Option<RuleFinding> {
    let mut sites = std::mem::take(&mut out.unmarked);
    let Some(ceiling) = ceiling else {
        for (site, finding) in sites {
            out.report(site, finding);
        }
        return None;
    };
    for (site, finding) in &mut sites {
        site.use_report_file(|| {
            crate::codebase::ts_resolver::normalize_path(
                &no_mistakes_invocation::RepoPath::resolve_native_path(
                    root,
                    Path::new(&finding.file),
                ),
            )
        });
    }
    keep_one_per_lock(&mut sites, true);
    let mut suppressed = super::super::suppression::suppress_domain_findings_with_sources(
        root,
        &mut sites,
        sources,
        |(_, finding)| SuppressionTarget {
            domain: "filesystem",
            rule: &finding.rule,
            file: &finding.file,
            line: Some(finding.line),
            reason: &finding.message,
            identity: None,
        },
    );
    for item in &mut suppressed {
        item.reason = rule.with_message(std::mem::take(&mut item.reason));
    }
    diagnostics.suppressed.extend(suppressed);
    keep_one_per_lock(&mut sites, false);
    let application = rule.name.as_deref().unwrap_or(super::RULE_ID);
    let config_file = config
        .loaded_config_path
        .relative_to(root)
        .unwrap_or_else(|| ".no-mistakes.yml".into());
    evaluate(application, config_file, ceiling, out, sites)
}

use super::{findings::FileOutcome, AnalysisDiagnostics};
use crate::codebase::rules::RuleFinding;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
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
    // Of two readings of one lock, keep the one `FileOutcome::settle` keeps.
    sites.sort_by(|left, right| {
        let placed = (left.0.is_placed(), right.0.is_placed());
        left.cmp(right).then(placed.0.cmp(&placed.1))
    });
    sites.dedup_by(|(site, finding), (previous, earlier)| {
        site == previous && finding.file == earlier.file && finding.line == earlier.line
    });
    diagnostics.suppressed.extend(
        super::super::suppression::suppress_domain_findings_with_sources(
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
        ),
    );
    sites.dedup_by(|(site, _), (previous, _)| site == previous);
    let application = rule.name.as_deref().unwrap_or(super::RULE_ID);
    let config_file = config
        .loaded_config_path
        .relative_to(root)
        .unwrap_or_else(|| ".no-mistakes.yml".into());
    no_mistakes_postgres_rules::lock_reason::ratchet::evaluate(
        application,
        config_file,
        ceiling,
        out,
        sites,
    )
}

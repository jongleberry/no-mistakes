use super::{finding, findings::FileOutcome, AnalysisDiagnostics};
use crate::codebase::rules::RuleFinding;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::suppression::SuppressionTarget;
use std::{cmp::Ordering, path::Path};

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
        out.findings
            .extend(sites.into_iter().map(|(_, finding)| finding));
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
    sites.sort_unstable();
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
    let count = sites.len();
    let application = rule.name.as_deref().unwrap_or(super::RULE_ID);
    let config_file = config
        .loaded_config_path
        .relative_to(root)
        .unwrap_or_else(|| ".no-mistakes.yml".into());
    let message = match count.cmp(&ceiling) {
        Ordering::Equal => return None,
        Ordering::Less => format!(
            "{application} found {count} unmarked PostgreSQL lock sites below options.maxUnmarked ({ceiling}). Lower options.maxUnmarked to {count}."
        ),
        Ordering::Greater => {
            out.findings.extend(sites.into_iter().map(|(_, finding)| finding));
            let message = format!(
                "{application} found {count} unmarked PostgreSQL lock sites exceeding options.maxUnmarked ({ceiling}). Add reasons to the unmarked locks."
            );
            out.findings.push(finding(config_file, 1, message, "max-unmarked".into()));
            return None;
        }
    };
    Some(finding(config_file, 1, message, "max-unmarked".into()))
}

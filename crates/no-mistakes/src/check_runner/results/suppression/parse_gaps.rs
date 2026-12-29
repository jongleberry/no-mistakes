//! Rule-specific directives take precedence. Filter parser diagnostics
//! only after both channels have passed through ordinary suppression.
use super::{
    suppress_domain_findings_with_sources, RuleFinding, SourceStore, SuppressedFinding,
    SuppressionTarget,
};
use crate::check_runner::parse_sites::{raw_prefix, sql_file};
use no_mistakes::codebase::rules::postgres_unanalyzable_schema::{parse_gap, PARSE_DIRECTIVE};
use std::collections::{BTreeMap, BTreeSet};

// Keep the directive as the public rule for audit and baseline accounting.
// The emitting rule owns the configured message, even for a shared directive.
#[derive(Default)]
pub(in crate::check_runner::results) struct Origins(
    BTreeMap<(String, String, usize, String), String>,
);

impl Origins {
    pub(in crate::check_runner::results) fn rule(
        &self,
        record: &SuppressedFinding,
    ) -> Option<&str> {
        if record.rule != PARSE_DIRECTIVE {
            return None;
        }
        let key = (
            record.domain.clone(),
            record.file.clone(),
            record.line?,
            record.reason.clone(),
        );
        self.0.get(&key).map(String::as_str)
    }
}

pub(super) fn suppress(
    root: &std::path::Path,
    sources: &SourceStore,
    filesystem: &mut Vec<RuleFinding>,
    advisories: &mut Vec<RuleFinding>,
    suppressed: &mut Vec<SuppressedFinding>,
) -> Origins {
    let mut origins = Origins::default();
    // A rule-specific directive can consume the only schema diagnostic
    // identifying a raw parser failure from another rule on this line.
    let lines: BTreeSet<_> = filesystem
        .iter()
        .chain(advisories.iter())
        .filter(|f| parse_gap(f).is_some() || (sql_file(f) && raw_prefix(f).is_some()))
        .map(|f| (f.file.clone(), f.line))
        .collect();
    super::suppress_rules(root, sources, filesystem, "filesystem", suppressed);
    super::suppress_rules(root, sources, advisories, "advisories", suppressed);
    if lines.is_empty() {
        return origins;
    }
    let start = suppressed.len();
    for (findings, domain) in [(&*filesystem, "filesystem"), (&*advisories, "advisories")] {
        let mut gaps: Vec<_> = findings
            .iter()
            .filter(|f| {
                parse_gap(f).is_some()
                    || (raw_prefix(f).is_some() && lines.contains(&(f.file.clone(), f.line)))
            })
            .collect();
        suppressed.extend(suppress_domain_findings_with_sources(
            root,
            &mut gaps,
            sources,
            |f| SuppressionTarget {
                domain,
                rule: PARSE_DIRECTIVE,
                file: &f.file,
                line: Some(f.line),
                reason: &f.message,
                identity: None,
            },
        ));
    }
    let hidden: BTreeSet<_> = suppressed[start..]
        .iter()
        .map(|f| (f.file.as_str(), f.line, f.reason.as_str()))
        .collect();
    if !hidden.is_empty() {
        for (findings, domain) in [(filesystem, "filesystem"), (advisories, "advisories")] {
            findings.retain(|f| {
                if !hidden.contains(&(f.file.as_str(), Some(f.line), f.message.as_str())) {
                    return true;
                }
                origins.0.insert(
                    (domain.to_owned(), f.file.clone(), f.line, f.message.clone()),
                    f.rule.clone(),
                );
                false
            });
        }
    }
    origins
}

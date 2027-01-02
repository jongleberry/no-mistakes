use super::{Compiled, RULE_ID};
use no_mistakes_postgres_engine::{CatalogIndexInfo, CatalogObjectRef, CatalogView, SchemaCatalog};
use no_mistakes_rule_kernel::allow_usage::AllowUsage;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    OnceLock,
};

pub fn evaluate(
    compiled: &Compiled,
    catalog: &SchemaCatalog,
    message: Option<&str>,
) -> Vec<RuleFinding> {
    evaluate_audited(compiled, catalog, message, None).0
}

pub fn evaluate_audited(
    compiled: &Compiled,
    catalog: &SchemaCatalog,
    message: Option<&str>,
    audit: Option<(&AllowUsage, &AllowUsage)>,
) -> (Vec<RuleFinding>, bool) {
    let incomplete = AtomicBool::new(false);
    let problems: BTreeMap<_, _> = catalog
        .views()
        .map(|view| (view.name.as_str(), OnceLock::new()))
        .collect();
    let views: Vec<_> = catalog.views().filter(|view| view.materialized).collect();
    let findings_by_view: Vec<Vec<RuleFinding>> = views
        .par_iter()
        .map(|view| {
            let mut messages = ViewMessages::default();
            let indexes = index_problems(catalog, view, compiled);
            if view.indexes.is_none() {
                incomplete.store(true, Ordering::Relaxed);
                messages.uncertain = indexes;
            } else {
                messages.proven = indexes;
            }
            ViewBounds {
                catalog,
                problems: &problems,
                compiled,
                base_usage: audit.map(|(_, base)| base),
                incomplete: &incomplete,
            }
            .expand(&view.name, &BTreeSet::new(), &mut Vec::new(), &mut messages);
            let target = CatalogObjectRef::MaterializedView(view.name.clone());
            if let Some((usage, _)) = audit {
                let mut matches = compiled.allow.matching_objects([&target]);
                // Suppress all findings for a matched view. Only proven
                // findings can establish that its allowance is used.
                let allowed = if messages.proven.is_empty() {
                    matches.any(|matched| matched)
                } else {
                    usage.suppress(matches)
                };
                if allowed {
                    return Vec::new();
                }
            }
            messages
                .proven
                .union(&messages.uncertain)
                .map(|message| catalog.schema_finding(RULE_ID, &compiled.path, &target, message))
                .collect()
        })
        .collect();
    let mut findings: Vec<_> = findings_by_view.into_iter().flatten().collect();
    if audit.is_none() {
        findings = compiled.allow.clone().apply(findings);
    }
    if !catalog.from_migrations() && views.iter().any(|view| view.indexes.is_none()) {
        findings.push(RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.to_string(),
            file: compiled.path.clone(),
            line: 1,
            message: format!(
                "{}: catalog lacks materialized-view index data; regenerate it with `no-mistakes postgres catalog --coverage complete` before checking view indexes",
                compiled.path
            ),
            import: None,
            target: None,
        });
    }
    if let Some(prefix) = message {
        for finding in &mut findings {
            finding.message = with_message(Some(prefix), std::mem::take(&mut finding.message));
        }
    }
    (findings, !incomplete.into_inner())
}

mod indexes;
use indexes::index_problems;
pub use indexes::usable;

mod bounds;
use bounds::{ViewBounds, ViewMessages};

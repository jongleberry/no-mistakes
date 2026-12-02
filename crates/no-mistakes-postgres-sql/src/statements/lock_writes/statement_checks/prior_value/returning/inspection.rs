use super::{wildcard, Referenced};
use crate::erased_visit::VisitErased;
use sqlparser::ast::{SelectItem, Update};

pub(in super::super) fn prior_reads(
    update: &Update,
    alias: &str,
    target_key: &str,
    prior: &[String],
    exposed: &[String],
) -> Option<Vec<String>> {
    let reads = referenced(update, alias, Some(target_key), prior, exposed)?;
    (reads.qualified || !reads.unqualified.is_empty()).then_some(reads.unqualified)
}

pub(in super::super) fn reads_source(update: &Update, alias: &str, exposed: &[String]) -> bool {
    referenced(update, alias, None, exposed, exposed)
        .is_none_or(|reads| reads.qualified || !reads.unqualified.is_empty())
}

fn referenced<'a>(
    update: &Update,
    alias: &'a str,
    target_key: Option<&'a str>,
    prior: &'a [String],
    exposed: &'a [String],
) -> Option<Referenced<'a>> {
    let mut reads = Referenced {
        alias,
        target_key,
        prior,
        exposed,
        assignments: true,
        qualified: false,
        unqualified: Vec::new(),
        scopes: Vec::new(),
        order: Vec::new(),
        source_scopes: Vec::new(),
        join_conditions: Vec::new(),
    };
    if update.assignments.visit_erased(&mut reads).is_break() {
        return None;
    }
    if let Some(items) = &update.returning {
        reads.assignments = false;
        reads.qualified = items
            .iter()
            .any(|item| matches!(item, SelectItem::Wildcard(_)) || wildcard::item(item, alias));
        if items.visit_erased(&mut reads).is_break() {
            return None;
        }
    }
    Some(reads)
}

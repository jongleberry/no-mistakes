//! A factory body is evidence for unmatched-worker abstention until all
//! references are accounted for. Only private, closed uses can discharge it.
use super::{referenced_symbol, QueueVisitor};
use crate::extract_model::OrderingKey;
use oxc_ast::ast::{CallExpression, Expression};
use std::collections::HashMap;

#[derive(Clone, Debug, Default)]
pub(super) struct Coverage {
    pub(super) references: usize,
    uses: HashMap<u32, (usize, usize)>,
    body: Option<usize>,
    pub(super) priority: Option<crate::facts::EnqueuePriority>,
    pub(super) dedup: bool,
    pub(super) raw_job: Option<String>,
    pub(super) ordering_key: Option<OrderingKey>,
}

impl Coverage {
    pub(super) fn new(references: usize) -> Self {
        Self {
            references,
            ..Self::default()
        }
    }
    fn complete(&self) -> bool {
        self.references > 0
            && self.references == self.uses.len()
            && self.uses.values().all(|(seen, expected)| seen == expected)
    }
}

impl super::Returned {
    pub(crate) fn record_options(
        &mut self,
        start: u32,
        evidence: &crate::facts::JobOptionEvidence,
    ) {
        let factory = self
            .definitions
            .get_mut(&self.bodies[&start])
            .expect("indexed factory");
        factory.options.clone_from(evidence);
    }
}

pub(super) fn account(
    v: &mut QueueVisitor<'_>,
    at: u32,
    factory: &CallExpression<'_>,
    call: &CallExpression<'_>,
) -> Option<()> {
    let expected = match call.callee.get_inner_expression() {
        Expression::CallExpression(_) => 1,
        Expression::Identifier(id) => {
            let scope = v.scoping?;
            let symbol = referenced_symbol(v, id)?;
            let init = v
                .object_bindings
                .lookup(id.name.as_str(), id.span.start)?
                .init?;
            // An alias, export or callback can escape the known call sites.
            if !matches!(init.get_inner_expression(), Expression::CallExpression(c) if c.span == factory.span)
                || v.facts.exported_values.contains(id.name.as_str())
            {
                return None;
            }
            scope.get_resolved_reference_ids(symbol).len()
        }
        _ => return None,
    };
    let coverage = &mut v.facts.returned.definitions.get_mut(&at)?.coverage;
    coverage
        .uses
        .entry(factory.span.start)
        .or_insert((0, expected))
        .0 += 1;
    Some(())
}

// Keep the original index alive until worker ownership and deferred
// ordering keys have settled. Only the producer is conditional on coverage.
pub(crate) fn hold(v: &mut QueueVisitor<'_>, start: u32, index: usize) {
    let at = v.facts.returned.bodies[&start];
    let site = &mut v.facts.producers[index];
    site.job = None;
    site.job_import = None;
    v.facts
        .returned
        .definitions
        .get_mut(&at)
        .expect("indexed body")
        .coverage
        .body = Some(index);
}

pub(crate) fn finish(v: &mut QueueVisitor<'_>) {
    let mut covered = std::collections::HashSet::new();
    for (name, at) in &v.facts.returned.exports {
        let factory = v
            .facts
            .returned
            .definitions
            .get_mut(at)
            .expect("indexed factory");
        let coverage = &mut factory.coverage;
        let exposed = v.facts.exported_values.contains(name)
            || v.facts.reexports.iter().any(|(_, local)| local == name)
            || v.facts.default_export_alias.as_ref() == Some(name);
        if let Some(index) = coverage.body {
            let site = &v.facts.producers[index];
            coverage.priority = Some(site.priority);
            coverage.dedup = site.self_dedup;
            coverage.raw_job.clone_from(&site.raw_job);
            coverage.ordering_key.clone_from(&site.ordering_key);
            if !exposed && coverage.complete() {
                covered.insert(index);
            }
        }
    }
    if !covered.is_empty() {
        let mut index = 0;
        v.facts.producers.retain(|_| {
            let keep = !covered.contains(&index);
            index += 1;
            keep
        });
    }
}

//! A trimmed fragment must not keep placeholder positions from text that was cut.

use super::{coordinate, sentinel, INTERNAL_PLACEHOLDER};
use crate::embedded::helpers::finalize::{finalize, Walked};
use crate::embedded::relative::PendingRelativeCall;
use crate::embedded::{EmbeddedSqlCall, EmbeddedSqlFragment, EmbeddedSqlVariant};
use std::collections::BTreeMap;

fn finish(fragments: &mut [EmbeddedSqlFragment]) {
    let mut calls: [EmbeddedSqlCall; 0] = [];
    let mut pending_calls: [PendingRelativeCall; 0] = [];
    let mut variants: [Vec<EmbeddedSqlVariant>; 0] = [];
    let spans = BTreeMap::new();
    let _ = finalize(
        Walked {
            calls: &mut calls,
            call_spans: &[],
            pending_calls: &mut pending_calls,
            pending_spans: &spans,
            query_starts: &mut Default::default(),
            fragments,
            fragment_variants: &mut variants,
        },
        &[],
        &crate::fx::FxHashMap::default(),
    );
}

fn fragment_site() -> crate::embedded::helpers::ImportedSite {
    use crate::embedded::helpers::{ImportedSite, SiteKind};
    ImportedSite {
        local: "scopeCondition".into(),
        member: None,
        kind: SiteKind::Sql,
        args: Vec::new(),
        value_used: true,
        line: 1,
        constant: Some(true),
        given: Vec::new(),
    }
}

fn finalize_text(sql: String, sites: &[crate::embedded::helpers::ImportedSite]) -> Option<String> {
    use super::extract;
    use crate::embedded::EmbeddedSqlKind;
    let facts = extract("singleton-append.ts");
    let pending = facts.pending_imported.first().expect("singleton pending");
    let mut call = pending.template.clone();
    call.variants.clear();
    call.kind = EmbeddedSqlKind::Dynamic;
    call.sql_text = Some(sql);
    let mut calls = [call];
    let mut relative = [];
    let mut fragments = [];
    let mut variants = [];
    let _ = finalize(
        Walked {
            calls: &mut calls,
            call_spans: &[pending.span],
            pending_calls: &mut relative,
            pending_spans: &BTreeMap::new(),
            query_starts: &mut Default::default(),
            fragments: &mut fragments,
            fragment_variants: &mut variants,
        },
        sites,
        &crate::fx::FxHashMap::default(),
    );
    assert!(calls[0].variants.is_empty());
    assert!(!calls[0].sql_text.as_deref().is_some_and(sentinel::contains));
    calls[0].sql_text.clone()
}

#[path = "finalize_cases/part1.rs"]
mod part1;

#[path = "finalize_cases/part2.rs"]
mod part2;

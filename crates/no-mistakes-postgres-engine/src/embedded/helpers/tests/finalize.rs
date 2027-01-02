//! Pending imported holes never expose projection markers in public SQL.

use super::{coordinate, sentinel, INTERNAL_PLACEHOLDER};
use crate::embedded::helpers::finalize::{finalize, Walked};
use crate::embedded::helpers::{ImportedSite, Sites};
use std::collections::BTreeMap;

fn imported_sites(items: &[ImportedSite]) -> Sites {
    let mut sites = Sites::default();
    for (offset, item) in (0..).zip(items) {
        sites.intern(offset, item.clone());
    }
    sites
}

fn fragment_site() -> ImportedSite {
    use crate::embedded::helpers::SiteKind;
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

fn finalize_text(sql: String, sites: &[ImportedSite]) -> Option<String> {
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
    let mut variants = [];
    let _ = finalize(
        Walked {
            calls: &mut calls,
            call_spans: &[pending.span],
            pending_calls: &mut relative,
            pending_spans: &BTreeMap::new(),
            query_starts: &mut Default::default(),
            fragments: &mut [],
            fragment_variants: &mut variants,
        },
        &imported_sites(sites),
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

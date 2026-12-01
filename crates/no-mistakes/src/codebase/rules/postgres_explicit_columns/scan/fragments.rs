use super::fragment_parse;
use super::CompiledOptions;
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::embedded::CallSqlFragment;
use crate::codebase::postgres::{EmbeddedSqlFileFacts, SchemaCatalog};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::fx::FxHashSet;
use std::path::Path;

mod advisory;
mod finding;
mod joined;
mod opaque;
mod piece_narrowing;
mod scope;
use joined::{JoinedPieces, Keep};
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "fragments/review_tests.rs"]
mod review_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "fragments/scope_tests.rs"]
mod scope_tests;
pub(super) use advisory::{check_executed_unresolved_star, ExecutedStarContext};

pub(super) fn scan_embedded_fragments(
    root: &Path,
    opts: &CompiledOptions,
    embedded: &[&EmbeddedSqlFileFacts],
    catalog: &SchemaCatalog,
    sources: &SourceStore,
    prepared: &dyn SqlFactContext,
    findings: &mut crate::codebase::rules::PostgresFindings,
) {
    for file in embedded {
        if file.call_fragments.is_empty() && file.param_append_fragments.is_empty() {
            continue;
        }
        let rel = relative_slash_path(root, &file.path);
        let source =
            no_mistakes_rule_kernel::source_access::read_language_source(sources, &file.path);
        let has_unanalyzable = file.calls.iter().any(|call| call.is_unanalyzable());
        let executed_append_sites: FxHashSet<u32> = if has_unanalyzable {
            FxHashSet::default()
        } else {
            file.calls
                .iter()
                .flat_map(|call| call.variants.iter())
                .flat_map(|variant| variant.append_sites.iter().copied())
                .collect()
        };
        let mut scanner = FileScanner {
            rel: &rel,
            source: source.as_deref(),
            opts,
            catalog,
            prepared,
            seen: FxHashSet::default(),
            advise_only: false,
            findings,
        };
        for span in &file.call_spans {
            if let Some(fragments) = file.call_fragments.get(span) {
                let pieces = JoinedPieces::new(fragments);
                for (index, fragment) in fragments.iter().enumerate() {
                    scanner.scan_fragment(fragment, &pieces, index);
                }
            }
        }
        let unexecuted = file.param_append_fragments.iter().filter(|fragment| {
            fragment
                .append_site
                .is_none_or(|site| !executed_append_sites.contains(&site))
        });
        for group in group_by_helper(unexecuted) {
            let owned: Vec<CallSqlFragment> = group.into_iter().cloned().collect();
            if owned[0].append_owner.is_none() {
                scanner.scan_fragment(&owned[0], &JoinedPieces::standalone(), 0);
                continue;
            }
            let pieces = JoinedPieces::helper(&owned);
            for (index, fragment) in owned.iter().enumerate() {
                scanner.scan_fragment(fragment, &pieces, index);
            }
        }
    }
}

struct FileScanner<'a> {
    rel: &'a str,
    source: Option<&'a str>,
    opts: &'a CompiledOptions,
    catalog: &'a SchemaCatalog,
    prepared: &'a dyn SqlFactContext,
    seen: FxHashSet<(u32, usize, bool, String)>,
    advise_only: bool,
    findings: &'a mut crate::codebase::rules::PostgresFindings,
}

impl FileScanner<'_> {
    fn scan_fragment(&mut self, fragment: &CallSqlFragment, pieces: &JoinedPieces, index: usize) {
        let stars =
            fragment_parse::extract_fragment_stars(&fragment.sql, fragment.context_sql.as_deref());
        if stars.is_empty() {
            return;
        }
        let mut context = fragment
            .context_sql
            .as_deref()
            .map(|ctx_sql| {
                if crate::codebase::postgres::embedded::helpers::sentinel::in_relation_slot(
                    ctx_sql,
                    ctx_sql.len(),
                ) {
                    fragment_parse::parse_context(&format!("{ctx_sql}{}", fragment.sql))
                } else {
                    fragment_parse::parse_context(ctx_sql)
                }
            })
            .unwrap_or_default();
        let mut star_ctes = fragment.context_sql.as_deref().map(|ctx_sql| {
            fragment_parse::visible_ctes_for_stars(
                ctx_sql,
                &fragment.sql,
                &stars,
                pieces.has_opaque_before(index),
            )
        });
        for (idx, star) in stars.iter().enumerate() {
            if star.returning && !self.opts.check_returning {
                continue;
            }
            let keep = pieces.keeps(index, star);
            if matches!(keep, Keep::Skip) {
                continue;
            }
            if star.within_function.as_ref().is_some_and(|func| {
                self.opts
                    .whole_row_functions
                    .iter()
                    .any(|allowed| allowed.eq_ignore_ascii_case(func))
            }) {
                continue;
            }
            if let Some(ctes_per_star) = star_ctes.as_mut() {
                context.ctes = std::mem::take(&mut ctes_per_star[idx]);
            }
            let line = fragment
                .line
                .saturating_add(star.line as u32)
                .saturating_sub(1)
                .max(1) as usize;
            self.advise_only = matches!(keep, Keep::Advise);
            self.resolve_star(star, &context, pieces, index, line, fragment.span.0);
            self.advise_only = false;
        }
    }
}

/// Appends to a builder parameter, grouped by the helper that makes them, in
/// source order. An append outside any function stands alone.
fn group_by_helper<'a>(
    fragments: impl Iterator<Item = &'a CallSqlFragment>,
) -> Vec<Vec<&'a CallSqlFragment>> {
    let mut groups: Vec<Vec<&CallSqlFragment>> = Vec::new();
    let mut by_owner: crate::fx::FxHashMap<u32, usize> = crate::fx::FxHashMap::default();
    for fragment in fragments {
        match fragment.append_owner {
            Some(owner) => {
                let at = *by_owner.entry(owner).or_insert_with(|| {
                    groups.push(Vec::new());
                    groups.len() - 1
                });
                groups[at].push(fragment);
            }
            None => groups.push(vec![fragment]),
        }
    }
    groups
}

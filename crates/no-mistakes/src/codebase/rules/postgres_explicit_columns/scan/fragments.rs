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
mod scope;
use joined::JoinedPieces;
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
        for fragment in &file.param_append_fragments {
            if fragment
                .append_site
                .is_none_or(|site| !executed_append_sites.contains(&site))
            {
                scanner.scan_fragment(fragment, &JoinedPieces::standalone(), 0);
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
    findings: &'a mut crate::codebase::rules::PostgresFindings,
}

impl FileScanner<'_> {
    fn scan_fragment(&mut self, fragment: &CallSqlFragment, pieces: &JoinedPieces, index: usize) {
        let stars =
            fragment_parse::extract_fragment_stars(&fragment.sql, fragment.context_sql.as_deref());
        if stars.is_empty() {
            return;
        }
        let context = fragment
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
        for star in &stars {
            if (star.returning && !self.opts.check_returning)
                || !pieces.keeps(index, star)
            {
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
            let line = fragment
                .line
                .saturating_add(star.line as u32)
                .saturating_sub(1)
                .max(1) as usize;
            self.resolve_star(star, &context, pieces, index, line, fragment.span.0);
        }
    }
}

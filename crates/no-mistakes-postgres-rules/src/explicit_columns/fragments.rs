use super::fragment_parse;
use super::StarPolicy;
use no_mistakes_postgres_engine::embedded::CallSqlFragment;
use no_mistakes_postgres_engine::fx::FxHashSet;
use no_mistakes_postgres_engine::{EmbeddedSqlFileFacts, SchemaCatalog, SqlObligationVerdict};
use no_mistakes_rule_kernel::finding::RuleFinding;

mod advisory;
mod finding;
mod helper_paths;
mod joined;
mod opaque;
mod piece_narrowing;
mod scope;
use joined::{JoinedPieces, Keep};
#[cfg(test)]
mod tests;

pub use advisory::{executed_unresolved_star, ExecutedStarContext};

pub struct FragmentEvaluation {
    pub findings: Vec<RuleFinding>,
    pub advisories: Vec<SqlObligationVerdict>,
    /// A star the pass could measure only with a table the catalog does not describe.
    pub needs_table_facts: bool,
}

pub fn evaluate_file_fragments(
    root: &std::path::Path,
    file: &EmbeddedSqlFileFacts,
    sources: &impl no_mistakes_rule_kernel::source_access::RuleSources,
    policy: &StarPolicy,
    catalog: &SchemaCatalog,
) -> Option<FragmentEvaluation> {
    use no_mistakes_rule_kernel::{
        paths::relative_slash_path, source_access::read_language_source,
    };
    if file.call_fragments.is_empty() && file.param_append_fragments.is_empty() {
        return None;
    }
    let rel = relative_slash_path(root, &file.path);
    let source = read_language_source(sources, &file.path);
    Some(evaluate_fragments(
        file,
        &rel,
        source.as_deref(),
        policy,
        catalog,
    ))
}

pub fn evaluate_fragments(
    file: &EmbeddedSqlFileFacts,
    rel: &str,
    source: Option<&str>,
    opts: &StarPolicy,
    catalog: &SchemaCatalog,
) -> FragmentEvaluation {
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
        rel,
        source,
        opts,
        catalog,
        seen: FxHashSet::default(),
        assumed_narrowing: Vec::new(),
        advise_only: false,
        findings: Vec::new(),
        advisories: Vec::new(),
        needs_table_facts: false,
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
    scanner.scan_helper_appends(unexecuted);
    scanner.flush_assumed_narrowing();
    FragmentEvaluation {
        findings: scanner.findings,
        advisories: scanner.advisories,
        needs_table_facts: scanner.needs_table_facts,
    }
}

struct FileScanner<'a> {
    rel: &'a str,
    source: Option<&'a str>,
    opts: &'a StarPolicy,
    catalog: &'a SchemaCatalog,
    seen: FxHashSet<(u32, usize, bool, String)>,
    assumed_narrowing: Vec<(u32, usize, bool, String)>,
    advise_only: bool,
    findings: Vec<RuleFinding>,
    advisories: Vec<SqlObligationVerdict>,
    needs_table_facts: bool,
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
                if no_mistakes_postgres_engine::embedded::helpers::sentinel::in_relation_slot(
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
            if self.opts.allows_whole_row(star.within_function.as_deref()) {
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

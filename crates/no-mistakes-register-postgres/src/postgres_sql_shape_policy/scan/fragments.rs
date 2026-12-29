use no_mistakes_core::codebase::postgres::prepared::PreparedSqlFragment;
use no_mistakes_core::codebase::postgres::statements::SqlFactSite;
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use no_mistakes_rule_kernel::finding::RuleFinding;

type Key = (String, usize, String, Option<String>);

struct PendingFinding {
    identity: Option<Key>,
    append_site: Option<u32>,
    source_offset: Option<usize>,
    inserted_row: usize,
    finding: RuleFinding,
}

#[derive(Default)]
pub(super) struct Findings {
    pending: Vec<PendingFinding>,
    active_complete: FxHashSet<Key>,
    disabled_complete: FxHashMap<Key, FxHashSet<u32>>,
}

impl Findings {
    pub(super) fn push_parse_failures(
        &mut self,
        rel: &str,
        output: &mut no_mistakes_core::codebase::rules::PostgresFindings,
        facts: &no_mistakes_core::codebase::postgres::SqlStatementFileFacts,
        source: Option<&str>,
        opts: &super::CompiledOptions,
        dedup: &mut no_mistakes_core::codebase::rules::VariantFindingDedup,
    ) {
        if !opts.fail_unanalyzable {
            return;
        }
        for (site, line) in facts.parse_failure_sites() {
            self.push_complete(
                output,
                facts,
                site,
                source,
                super::finding(
                    rel,
                    line,
                    "SQL could not be analyzed for shape policy",
                    opts.shapes.unanalyzable_target(),
                ),
                dedup,
            );
        }
    }

    pub(super) fn push_complete(
        &mut self,
        output: &mut no_mistakes_core::codebase::rules::PostgresFindings,
        facts: &no_mistakes_core::codebase::postgres::SqlStatementFileFacts,
        site: SqlFactSite,
        source: Option<&str>,
        finding: RuleFinding,
        dedup: &mut no_mistakes_core::codebase::rules::VariantFindingDedup,
    ) {
        if let Some(locations) = &facts.variant_locations {
            if let Some(offset) = locations
                .position(site.clone())
                .and_then(|position| position.source_offset)
            {
                let identity = key(&finding, offset);
                let disabled = source.is_some_and(|source| {
                    no_mistakes_core::codebase::ts_source::written_disable_directive(
                        source,
                        Some(locations.original_call_line),
                        &finding.rule,
                    )
                    .is_some()
                });
                if disabled {
                    self.disabled_complete
                        .entry(identity)
                        .or_default()
                        .extend(locations.append_sites.iter().copied());
                } else {
                    self.active_complete.insert(identity);
                }
            }
        }
        dedup.push(output, facts, site, source, finding);
    }

    pub(super) fn push(
        &mut self,
        fragment: &PreparedSqlFragment,
        site: SqlFactSite,
        source: Option<&str>,
        mut finding: RuleFinding,
    ) {
        let offset = fragment.fragment_source_position(source, site);
        let disabled_host = fragment.enumerated
            && source.is_some_and(|source| {
                no_mistakes_core::codebase::ts_source::written_disable_directive(
                    source,
                    Some(fragment.original_line),
                    &finding.rule,
                )
                .is_some()
            });
        let host = disabled_host.then_some(fragment.original_line as usize);
        let inserted_row = relocate(&mut finding, fragment, source, offset, host);
        self.pending.push(PendingFinding {
            identity: offset
                .filter(|_| !disabled_host)
                .map(|offset| key(&finding, offset)),
            append_site: fragment.append_site,
            source_offset: offset,
            inserted_row,
            finding,
        });
    }

    pub(super) fn extend(self, output: &mut no_mistakes_core::codebase::rules::PostgresFindings) {
        // Active executions deduplicate shared physical tokens globally. A
        // disabled execution owns only the append sites that contributed its
        // SQL, so an unrelated active builder remains independently checked.
        let mut seen = self.active_complete;
        for PendingFinding {
            identity,
            append_site,
            source_offset,
            inserted_row,
            finding,
        } in self.pending
        {
            if let Some(identity) = identity {
                let owned_disabled = append_site.is_some_and(|site| {
                    self.disabled_complete
                        .get(&identity)
                        .is_some_and(|sites| sites.contains(&site))
                });
                if seen.contains(&identity) || owned_disabled {
                    continue;
                }
                if source_offset.is_some() {
                    seen.insert(identity);
                }
            }
            output.push_inserted(finding, source_offset, inserted_row);
        }
    }
}

/// Moves a finding from its counted line, the fragment's line and the lines of
/// SQL above it, to the line to report: `host`, the line its text is written
/// on, or a line of the argument that inserts it. In the last case, returns its
/// line in the SQL, which tells findings on one reported line apart.
pub(super) fn relocate(
    finding: &mut RuleFinding,
    fragment: &PreparedSqlFragment,
    source: Option<&str>,
    offset: Option<usize>,
    host: Option<usize>,
) -> usize {
    let counted = finding.line;
    let sql_line = counted.saturating_sub(fragment.line.saturating_sub(1) as usize);
    let line = host.unwrap_or_else(|| fragment.display_line(source, offset, sql_line));
    if line == counted {
        return 0;
    }
    let prefix = format!("{}:{counted}:", finding.file);
    // Every finding here comes from scan::finding's file:line prefix.
    finding.message = format!(
        "{}:{line}:{}",
        finding.file,
        &finding.message[prefix.len()..]
    );
    finding.line = line;
    if host.is_none() && offset.is_none() {
        sql_line
    } else {
        0
    }
}

fn key(finding: &RuleFinding, offset: usize) -> Key {
    (
        finding.file.clone(),
        offset,
        finding.rule.clone(),
        finding.target.clone(),
    )
}

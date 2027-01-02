use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::check_facts::CheckFileFacts;
use no_mistakes_core::codebase::postgres_analysis::UnprovenMemberQuerySite;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, FileIdMap};
use no_mistakes_postgres_engine::embedded::UnprovenMemberQuery;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

fn queries_in_file(facts: &CheckFileFacts) -> BTreeMap<(u32, u32), &UnprovenMemberQuery> {
    facts
        .postgres()
        .embedded_sql
        .iter()
        .flat_map(|(_, embedded)| &embedded.unproven_member_queries)
        .map(|site| (site.span, site))
        .collect()
}

pub(crate) fn count_unproven_member_queries<'a>(
    files: impl IntoIterator<Item = &'a CheckFileFacts>,
) -> u32 {
    files.into_iter().fold(0u32, |total, facts| {
        total.saturating_add(queries_in_file(facts).len() as u32)
    })
}

pub(crate) fn unproven_sites(
    root: &Path,
    files: &FileIdMap<Arc<CheckFileFacts>>,
) -> Vec<UnprovenMemberQuerySite> {
    let mut sites = Vec::new();
    for (path, facts) in files {
        let queries = queries_in_file(facts);
        if queries.is_empty() {
            continue;
        }
        let file = relative_slash_path(root, path);
        sites.extend(queries.into_values().map(|query| UnprovenMemberQuerySite {
            file: file.clone(),
            line: query.line,
            receiver: query.receiver.clone(),
            reason: Some(query.reason.clone().unwrap_or_else(|| {
                "receiver origin is unclear; bind it once with an explicit configured executor type".into()
            })),
        }));
    }
    sites.sort_unstable_by(|a, b| {
        (&a.file, a.line, &a.receiver).cmp(&(&b.file, b.line, &b.receiver))
    });
    sites
}

pub(super) fn note_unproven_member_queries(count: u32) {
    if count == 0 {
        return;
    }
    if let Some(observer) =
        no_mistakes_core::diagnostics::current().filter(|observer| observer.verbose())
    {
        observer.increment("postgres.unproven_member_query_sql", u64::from(count));
    }
}

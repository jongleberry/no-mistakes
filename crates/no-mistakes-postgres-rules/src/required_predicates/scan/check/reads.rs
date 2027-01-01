use super::{
    table_matches, textual_require, CompiledRelation, Finding, Read, SchemaCatalog, SqlFactSite,
};
use no_mistakes_postgres_engine::SqlSelectFact;

pub(super) fn textual_findings(
    file: &str,
    select_index: usize,
    select: &SqlSelectFact,
    configured: &CompiledRelation,
    catalog: Option<&SchemaCatalog>,
    disabled: &impl Fn(SqlFactSite, usize) -> bool,
) -> Vec<(SqlFactSite, Finding)> {
    let mut findings = Vec::new();
    let mut matched = false;
    for (index, relation) in select.relations.iter().enumerate() {
        if !table_matches(&relation.table, &configured.table) {
            continue;
        }
        matched = true;
        // The SELECT site already tracks the first relation, even when an
        // interpolated identifier maps back to the caller. Keep its token
        // for same-line grouping and for directives on the original line.
        let (site, line) = if index == 0
            || select.line == relation.line
            || disabled(SqlFactSite::Select(select_index), select.line)
        {
            (SqlFactSite::Select(select_index), select.line)
        } else {
            (SqlFactSite::Relation(select_index, index), relation.line)
        };
        let read = Read::select(select).at(index);
        findings.extend(
            textual_require(file, &read, configured, line, catalog)
                .into_iter()
                .map(|finding| (site.clone(), finding.into())),
        );
    }
    if !matched
        && select
            .tables
            .iter()
            .any(|table| table_matches(table, &configured.table))
    {
        let read = Read::select(select);
        findings.extend(
            textual_require(file, &read, configured, select.line, catalog)
                .into_iter()
                .map(|finding| (SqlFactSite::Select(select_index), finding.into())),
        );
    }
    findings
}

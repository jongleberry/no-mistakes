use super::{table_matches, textual_require, CompiledOptions, Finding, Read};
use no_mistakes_postgres_engine::{SchemaCatalog, SqlRelationPredicateFact};

/// Textual `require` findings of one `UPDATE` or `DELETE`, each with the index
/// of the relation instance it is reported on.
pub(super) fn textual_findings(
    file: &str,
    group: &[SqlRelationPredicateFact],
    opts: &CompiledOptions,
    catalog: Option<&SchemaCatalog>,
) -> Vec<(usize, Finding)> {
    let read = Read::write(group);
    let mut findings = Vec::new();
    for configured in &opts.relations {
        let Some(index) = group
            .iter()
            .position(|relation| table_matches(&relation.table, &configured.table))
        else {
            continue;
        };
        findings.extend(
            textual_require(file, &read, configured, group[index].line, catalog)
                .into_iter()
                .map(|finding| (index, finding.into())),
        );
    }
    findings
}

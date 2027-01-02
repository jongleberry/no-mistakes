use super::super::{CompiledOptions, CompiledRelation};
use super::catalog;
use super::sql_finding;
use no_mistakes_postgres_engine::statements::SqlFactSite;
use no_mistakes_postgres_engine::{SchemaCatalog, SqlRelationPredicateFact, SqlStatementFileFacts};
use no_mistakes_rule_kernel::finding::RuleFinding;

pub struct Finding {
    pub finding: RuleFinding,
    pub uncertain_subcheck: Option<(String, no_mistakes_postgres_engine::SqlResidualReason)>,
}

pub(super) fn owner_gap(name: String) -> (String, no_mistakes_postgres_engine::SqlResidualReason) {
    (
        name,
        no_mistakes_postgres_engine::SqlResidualReason::UnknownRelationOwner,
    )
}

impl From<RuleFinding> for Finding {
    fn from(finding: RuleFinding) -> Self {
        Self {
            finding,
            uncertain_subcheck: None,
        }
    }
}

pub(super) use super::columns::{
    effective_columns, exempt, import_for, table_matches, textual_require, Read,
};
mod reads;
mod writes;

/// Whether `partitionKeys` is on and `file` uses a table `catalog` does not describe.
pub fn needs_partition_facts(
    file: &SqlStatementFileFacts,
    opts: &CompiledOptions,
    catalog: &SchemaCatalog,
) -> bool {
    opts.partition_keys
        && file
            .selects
            .iter()
            .map(|select| &select.relations)
            .chain(&file.updates)
            .chain(&file.deletes)
            .flatten()
            .any(|relation| {
                !exempt(&relation.table, &opts.partition_key_exemptions)
                    && crate::relations::unknown_user_table(catalog, &relation.table)
            })
}

pub fn statement_findings(
    file: &str,
    facts: &SqlStatementFileFacts,
    opts: &CompiledOptions,
    catalog: Option<&SchemaCatalog>,
    disabled: impl Fn(SqlFactSite, usize) -> bool,
) -> Vec<(SqlFactSite, Finding)> {
    let mut findings = super::keys::findings(file, facts, opts);
    for (select_index, select) in facts.selects.iter().enumerate() {
        if super::probes::bounded(select, facts, catalog) {
            continue;
        }
        for configured in &opts.relations {
            findings.extend(reads::textual_findings(
                file,
                select_index,
                select,
                configured,
                catalog,
                &disabled,
            ));
        }
        let word = if select.in_insert_select {
            "INSERT … SELECT"
        } else {
            "SELECT"
        };
        findings.extend(
            relation_findings(file, &select.relations, word, opts, catalog)
                .into_iter()
                .map(|(relation_index, finding)| {
                    (SqlFactSite::Relation(select_index, relation_index), finding)
                }),
        );
    }
    for (group_index, group) in facts.updates.iter().enumerate() {
        let site = |index| SqlFactSite::UpdateRelation(group_index, index);
        findings.extend(
            writes::textual_findings(file, group, opts, catalog)
                .into_iter()
                .chain(relation_findings(file, group, "UPDATE", opts, catalog))
                .map(|(index, finding)| (site(index), finding)),
        );
    }
    for (group_index, group) in facts.deletes.iter().enumerate() {
        let site = |index| SqlFactSite::DeleteRelation(group_index, index);
        findings.extend(
            writes::textual_findings(file, group, opts, catalog)
                .into_iter()
                .chain(relation_findings(file, group, "DELETE", opts, catalog))
                .map(|(index, finding)| (site(index), finding)),
        );
    }
    findings
}

fn relation_findings(
    file: &str,
    relations: &[SqlRelationPredicateFact],
    word: &str,
    opts: &CompiledOptions,
    catalog_ref: Option<&SchemaCatalog>,
) -> Vec<(usize, Finding)> {
    let mut findings = Vec::new();
    for (index, relation) in relations.iter().enumerate() {
        let evidence = effective_columns(relations, index, catalog_ref);
        for configured in &opts.relations {
            if !table_matches(&relation.table, &configured.table) {
                continue;
            }
            findings.extend(
                missing_columns(file, relation, word, configured, &evidence)
                    .into_iter()
                    .map(|finding| (index, finding)),
            );
        }
        if opts.partition_keys {
            findings.extend(
                catalog::partition_columns(
                    file,
                    relation,
                    word,
                    opts,
                    catalog_ref,
                    &evidence.present,
                )
                .into_iter()
                .map(|(required, finding)| {
                    let uncertain_subcheck = (evidence.unresolved_alias
                        || evidence.uncertain.contains(required))
                    .then(|| "partition-key".to_owned());
                    (
                        index,
                        Finding {
                            finding,
                            uncertain_subcheck: uncertain_subcheck.map(owner_gap),
                        },
                    )
                }),
            );
        }
    }
    findings
}

fn missing_columns(
    file: &str,
    relation: &SqlRelationPredicateFact,
    word: &str,
    configured: &CompiledRelation,
    evidence: &super::columns::EffectiveColumns,
) -> Vec<Finding> {
    configured
        .require_columns
        .iter()
        .filter(|required| !evidence.present.contains(&required.name))
        .map(|required| {
            let uncertain_subcheck = (evidence.unresolved_alias
                || evidence.uncertain.contains(&required.name))
            .then(|| {
                format!(
                    "relation:{}:column:{}",
                    configured.table, required.configured
                )
            });
            let required = &required.configured;
            let finding = sql_finding(
                file,
                relation.line.max(1),
                &format!(
                    "{word} on {} does not constrain required column {required}",
                    relation.table
                ),
                Some(relation.table.as_str()),
                Some(import_for(relation, required)),
            );
            Finding {
                finding,
                uncertain_subcheck: uncertain_subcheck.map(owner_gap),
            }
        })
        .collect()
}

use super::super::{CompiledOptions, CompiledRelation};
use super::catalog;
use crate::codebase::postgres::statements::SqlFactSite;
use crate::codebase::postgres::{SchemaCatalog, SqlRelationPredicateFact, SqlStatementFileFacts};
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) struct Finding {
    pub(super) finding: RuleFinding,
    pub(super) uncertain_subcheck: Option<String>,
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
    effective_columns, exempt, import_for, sql_finding, table_matches, textual_require,
};

pub(super) fn statement_findings(
    file: &str,
    facts: &SqlStatementFileFacts,
    opts: &CompiledOptions,
    catalog: Option<&SchemaCatalog>,
) -> Vec<(SqlFactSite, Finding)> {
    let mut findings = Vec::new();
    for (select_index, select) in facts.selects.iter().enumerate() {
        if super::probes::bounded(select, facts, catalog) {
            continue;
        }
        findings.extend(
            textual_require(file, select, opts)
                .into_iter()
                .map(|finding| (SqlFactSite::Select(select_index), finding.into())),
        );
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
        findings.extend(
            relation_findings(file, group, "UPDATE", opts, catalog)
                .into_iter()
                .map(|(index, finding)| (SqlFactSite::UpdateRelation(group_index, index), finding)),
        );
    }
    for (group_index, group) in facts.deletes.iter().enumerate() {
        findings.extend(
            relation_findings(file, group, "DELETE", opts, catalog)
                .into_iter()
                .map(|(index, finding)| (SqlFactSite::DeleteRelation(group_index, index), finding)),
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
                            uncertain_subcheck,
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
                uncertain_subcheck,
            }
        })
        .collect()
}

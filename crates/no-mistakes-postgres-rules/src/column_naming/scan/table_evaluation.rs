use super::super::compiled::Compiled;
use super::super::require::stale_exempt;
use super::super::RULE_ID;
use super::{apply_message, column_texts, ignore_matches, Evaluation};
use no_mistakes_postgres_engine::{catalog_finding, CatalogObjectRef, CatalogTable, SchemaCatalog};
use no_mistakes_rule_kernel::finding::{sort_findings, RuleFinding};
use std::collections::BTreeSet;

pub struct TableEvaluation {
    findings: Vec<(CatalogObjectRef, RuleFinding)>,
    used_ignore_patterns: BTreeSet<usize>,
}

impl TableEvaluation {
    pub fn empty() -> Self {
        Self {
            findings: Vec::new(),
            used_ignore_patterns: BTreeSet::new(),
        }
    }

    pub fn merge(mut self, mut other: Self) -> Self {
        self.findings.append(&mut other.findings);
        self.used_ignore_patterns.extend(other.used_ignore_patterns);
        self
    }
}

pub fn evaluate_table(
    catalog: &SchemaCatalog,
    compiled: &Compiled,
    path: &str,
    table: &CatalogTable,
) -> TableEvaluation {
    let mut table_ignore_matches = None;
    let mut findings = Vec::new();
    for column in &table.columns {
        if compiled.skip_generated && column.generated.is_some() {
            continue;
        }
        let texts = column_texts(column, table, catalog, compiled);
        if texts.is_empty() {
            continue;
        }
        let matches = table_ignore_matches
            .get_or_insert_with(|| ignore_matches(&compiled.ignore, &table.name));
        if !matches.is_empty() {
            break;
        }
        let object = CatalogObjectRef::Column {
            table: table.name.clone(),
            column: column.name.clone(),
        };
        let line = catalog.column_line(&table.name, &column.name);
        for text in texts {
            let mut finding = catalog_finding(RULE_ID, path, &object, &text);
            finding.line = line;
            findings.push((object.clone(), finding));
        }
    }
    TableEvaluation {
        findings,
        used_ignore_patterns: table_ignore_matches.unwrap_or_default(),
    }
}

pub fn finish_evaluation(
    catalog: &SchemaCatalog,
    compiled: &Compiled,
    path: &str,
    table_evaluation: TableEvaluation,
) -> Evaluation {
    let mut used_ignore_patterns = vec![false; compiled.ignore.len()];
    for index in table_evaluation.used_ignore_patterns {
        used_ignore_patterns[index] = true;
    }
    let mut findings = table_evaluation.findings;
    apply_message(compiled, findings.iter_mut().map(|(_, finding)| finding));
    let mut findings = compiled
        .allow
        .clone()
        .bind_catalog_columns(catalog)
        .with_unused_audit(
            catalog.can_audit_column_allowances()
                && catalog.first_unknown_shape_column_type().is_none(),
        )
        .apply_objects(path, findings);
    findings.extend(stale_exempt(catalog, compiled, path));
    sort_findings(&mut findings);
    Evaluation {
        findings,
        used_ignore_patterns,
    }
}

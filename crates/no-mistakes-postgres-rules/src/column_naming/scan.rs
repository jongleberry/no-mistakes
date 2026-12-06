use super::compile::lists_type;
use super::compiled::Compiled;
use super::foreign::foreign_key_texts;
use super::require::{require_text, stale_exempt};
use super::reserved::reserved_texts;
use super::singular::join_or;
use super::RULE_ID;
use no_mistakes_postgres_engine::{
    catalog_finding, CatalogColumn, CatalogObjectRef, CatalogTable, SchemaCatalog,
};
use no_mistakes_rule_kernel::finding::{sort_findings, RuleFinding};

pub struct Evaluation {
    pub findings: Vec<RuleFinding>,
    pub used_ignore_patterns: Vec<bool>,
}

pub fn evaluate(catalog: &SchemaCatalog, compiled: &Compiled, path: &str) -> Evaluation {
    let mut used_ignore_patterns = vec![false; compiled.ignore.len()];
    let mut findings = Vec::new();
    for table in catalog.logical_tables() {
        for column in &table.columns {
            if compiled.skip_generated && column.generated.is_some() {
                continue;
            }
            let texts = column_texts(column, table, catalog, compiled);
            if texts.is_empty()
                || suppress_ignored(&compiled.ignore, &table.name, &mut used_ignore_patterns)
            {
                continue;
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
    }
    apply_message(compiled, findings.iter_mut().map(|(_, finding)| finding));
    let mut findings = compiled
        .allow
        .clone()
        .bind_catalog_columns(catalog)
        .apply_objects(path, findings);
    findings.extend(stale_exempt(catalog, compiled, path));
    sort_findings(&mut findings);
    Evaluation {
        findings,
        used_ignore_patterns,
    }
}

fn suppress_ignored(ignore: &[regex::Regex], table_name: &str, used: &mut [bool]) -> bool {
    let mut suppressed = false;
    for (slot, pattern) in used.iter_mut().zip(ignore) {
        if pattern.is_match(table_name) {
            *slot = true;
            suppressed = true;
        }
    }
    suppressed
}

fn column_texts(
    column: &CatalogColumn,
    table: &CatalogTable,
    catalog: &SchemaCatalog,
    compiled: &Compiled,
) -> Vec<String> {
    let mut texts = Vec::new();
    texts.extend(type_texts(column, compiled));
    texts.extend(name_type_texts(column, compiled));
    if let Some(text) = forbidden_text(column, compiled) {
        texts.push(text);
    }
    texts.extend(foreign_key_texts(column, table, compiled));
    let reserved = reserved_texts(column, table, catalog, compiled);
    let reserved_hit = !reserved.is_empty();
    texts.extend(reserved);
    if !reserved_hit {
        texts.extend(require_text(column, table, compiled));
    }
    texts
}

fn type_texts(column: &CatalogColumn, compiled: &Compiled) -> Vec<String> {
    compiled
        .type_rules
        .iter()
        .filter(|rule| {
            lists_type(&rule.types, &column.data_type) && !rule.pattern.is_match(&column.name)
        })
        .map(|rule| {
            let mut text = format!(
                "{} column name does not match {}",
                column.data_type, rule.raw
            );
            if let Some(hint) = &rule.hint {
                text.push_str(&format!(" ({hint})"));
            }
            text
        })
        .collect()
}

fn name_type_texts(column: &CatalogColumn, compiled: &Compiled) -> Vec<String> {
    compiled
        .name_type_rules
        .iter()
        .filter(|rule| {
            rule.pattern.is_match(&column.name) && !lists_type(&rule.types, &column.data_type)
        })
        .map(|rule| {
            let mut text = format!(
                "column name matches {} but its type is {}; use {}",
                rule.raw,
                column.data_type,
                join_or(&rule.types)
            );
            if let Some(hint) = &rule.hint {
                text.push_str(&format!(" ({hint})"));
            }
            text
        })
        .collect()
}

fn forbidden_text(column: &CatalogColumn, compiled: &Compiled) -> Option<String> {
    compiled
        .forbidden
        .iter()
        .find(|rule| rule.pattern.is_match(&column.name))
        .map(|rule| {
            format!(
                "column name matches forbidden pattern {}; {}",
                rule.raw, rule.hint
            )
        })
}

fn apply_message<'a>(compiled: &Compiled, findings: impl Iterator<Item = &'a mut RuleFinding>) {
    let Some(message) = compiled
        .message
        .as_deref()
        .filter(|message| !message.trim().is_empty())
    else {
        return;
    };
    for finding in findings {
        let target = finding.target.as_deref().unwrap_or_default();
        finding.message = format!("{}: {target}: {message}", finding.file);
    }
}

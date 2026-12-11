use super::compile::Compiled;
use super::text::{excuse_text, never_text, ordinary_text};
use super::RULE_ID;
use no_mistakes_postgres_engine::{catalog_finding, CatalogObjectRef, SchemaCatalog};
use no_mistakes_rule_kernel::finding::{sort_findings, RuleFinding};
use std::collections::{BTreeMap, BTreeSet};

pub fn evaluate(catalog: &SchemaCatalog, compiled: &Compiled, path: &str) -> Vec<RuleFinding> {
    let enums = enum_names(catalog);
    let allow = compiled.allow.clone().bind_catalog_columns(catalog);
    let mut ordinary = Vec::new();
    let mut never = Vec::new();
    let mut never_types = BTreeMap::new();
    let mut deferred_allowances = BTreeSet::new();
    for table in catalog.logical_tables() {
        for column in &table.columns {
            let Some(element) = element_type(&column.data_type) else {
                continue;
            };
            let uncertain_exemption = compiled.allow_enums && column.uncertain_type_owner();
            if !uncertain_exemption && skipped(element, compiled, &enums) {
                continue;
            }
            let object = CatalogObjectRef::Column {
                table: table.name.clone(),
                column: column.name.clone(),
            };
            if uncertain_exemption {
                deferred_allowances.extend(
                    allow
                        .entry_objects()
                        .zip(allow.matching_objects([&object]))
                        .filter_map(|((_, selector), matched)| {
                            matched.then_some(selector.to_owned())
                        }),
                );
                continue;
            }
            if Compiled::listed(&compiled.never, element) {
                let matching = allow.matching_objects([&object]);
                for ((_, selector), matched) in allow.entry_objects().zip(matching) {
                    if matched {
                        never_types
                            .insert(selector.to_owned(), (object.clone(), element.to_string()));
                    }
                }
                never.push(catalog_finding(
                    RULE_ID,
                    path,
                    &object,
                    &never_text(element),
                ));
            } else {
                let finding =
                    catalog_finding(RULE_ID, path, &object, &ordinary_text(&column.data_type));
                ordinary.push((object, finding));
            }
        }
    }
    apply_message(compiled, ordinary.iter_mut().map(|(_, finding)| finding));
    apply_message(compiled, never.iter_mut());
    let mut findings = allow.apply_objects(path, ordinary);
    findings.retain(|finding| {
        finding.target.as_deref().is_none_or(|target| {
            !never_types.contains_key(target) && !deferred_allowances.contains(target)
        })
    });
    findings.extend(never);
    findings.extend(never_types.into_iter().map(|(target, (object, element))| {
        catalog_finding(RULE_ID, path, &object, &excuse_text(&target, &element))
    }));
    sort_findings(&mut findings);
    findings
}

fn skipped(element: &str, compiled: &Compiled, enums: &BTreeSet<String>) -> bool {
    if Compiled::listed(&compiled.allow_types, element) {
        return true;
    }
    if !compiled.allow_enums {
        return false;
    }
    let lower = element.to_ascii_lowercase();
    if lower.contains('.') {
        return enums.contains(&lower);
    }
    enums.contains(&lower) || enums.contains(unqualified(&lower))
}

fn enum_names(catalog: &SchemaCatalog) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let local_names = catalog
        .schema_enums()
        .map(|enum_type| enum_type.name.to_ascii_lowercase())
        .collect::<BTreeSet<_>>();
    for enum_type in catalog.enums() {
        let lower = enum_type.name.to_ascii_lowercase();
        if local_names.contains(&lower) {
            names.insert(unqualified(&lower).to_string());
        }
        names.insert(lower);
    }
    names
}

fn unqualified(name: &str) -> &str {
    name.rsplit_once('.').map(|(_, tail)| tail).unwrap_or(name)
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

pub(super) fn element_type(data_type: &str) -> Option<&str> {
    if !data_type.ends_with("[]") {
        return None;
    }
    let mut end = data_type.len();
    while end >= 2 && data_type[..end].ends_with("[]") {
        end -= 2;
    }
    Some(&data_type[..end])
}

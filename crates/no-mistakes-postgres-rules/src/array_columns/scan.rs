use super::compile::Compiled;
use super::text::{excuse_text, never_text, ordinary_text};
use super::unresolved::deferral;
use super::RULE_ID;
use no_mistakes_postgres_engine::{catalog_finding, CatalogObjectRef, SchemaCatalog};
use no_mistakes_postgres_sql::decoded_parts;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::finding::{sort_findings, RuleFinding};
use std::collections::{BTreeMap, BTreeSet};

pub fn evaluate(catalog: &SchemaCatalog, compiled: &Compiled, path: &str) -> Vec<RuleFinding> {
    evaluate_with_deferred(catalog, compiled, path, &mut crate::Deferred::default())
}

pub fn evaluate_with_deferred(
    catalog: &SchemaCatalog,
    compiled: &Compiled,
    path: &str,
    warning: &mut crate::Deferred,
) -> Vec<RuleFinding> {
    let local_enum_names = compiled.allow_enums.then(|| {
        catalog
            .schema_enums()
            .map(|entry| {
                let name = entry
                    .name
                    .rsplit_once('.')
                    .map_or(entry.name.as_str(), |(_, bare)| bare);
                name.to_ascii_lowercase()
            })
            .collect::<BTreeSet<_>>()
    });
    let allow = compiled.allow.clone().bind_catalog_columns(catalog);
    let audit =
        catalog.can_audit_shape_inventory_allowances() || catalog.can_audit_column_allowances();
    let audit_targets = audit && allow.entry_objects().next().is_some();
    let mut deferred = Vec::new();
    let mut ordinary = Vec::new();
    let mut never = Vec::new();
    let mut never_types = BTreeMap::new();
    for table in catalog.logical_tables() {
        for column in &table.columns {
            let origin = catalog.unknown_shape_column_type(&table.name, &column.name);
            let element = element_type(&column.data_type);
            let shadowed_exemption =
                element.is_some() && compiled.allow_enums && column.uncertain_type_owner();
            let pending = origin.and_then(|_| {
                deferral(
                    &column.data_type,
                    compiled.allow_enums,
                    &compiled.allow_types,
                )
            });
            if shadowed_exemption || pending.is_some() {
                if let (Some(origin), Some(reason)) = (origin, pending) {
                    if reason.warns(|| {
                        audit_targets
                            && allow
                                .matching_objects([&column_object(&table.name, &column.name)])
                                .any(|matched| matched)
                    }) {
                        warning.record(origin);
                    }
                }
                // The audit matches deferred objects against individual entries.
                if audit_targets {
                    deferred.push(column_object(&table.name, &column.name));
                }
                continue;
            }
            let Some(element) = element else {
                continue;
            };
            let object = column_object(&table.name, &column.name);
            if Compiled::listed(&compiled.allow_types, element)
                || local_enum_names.as_ref().is_some_and(|names| {
                    column.authored_array_type.is_none()
                        && catalog
                            .shape_column_domain_type(&table.name, &column.name)
                            .is_none()
                        && matches_enum(catalog, names, element)
                })
            {
                continue;
            }
            // Ordering-coverage rows never carry enum definitions, so an
            // element type that no evidence recognizes may still be an
            // allowed enum on a purely ordering-sourced column.
            if compiled.allow_enums
                && catalog.shape_ordering_column(&table.name, &column.name)
                && !no_mistakes_postgres_sql::schema_state::is_builtin_format_type(element)
            {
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
    let mut findings = allow
        .with_unused_audit(audit)
        .apply_objects_with_deferred(path, ordinary, &deferred);
    findings.retain(|finding| {
        finding
            .target
            .as_deref()
            .is_none_or(|target| !never_types.contains_key(target))
    });
    findings.extend(never);
    findings.extend(never_types.into_iter().map(|(target, (object, element))| {
        catalog_finding(RULE_ID, path, &object, &excuse_text(&target, &element))
    }));
    sort_findings(&mut findings);
    findings
}

pub(super) fn column_object(table: &str, column: &str) -> CatalogObjectRef {
    CatalogObjectRef::Column {
        table: table.to_owned(),
        column: column.to_owned(),
    }
}

fn matches_enum(catalog: &SchemaCatalog, local_names: &BTreeSet<String>, element: &str) -> bool {
    if !element.contains(['.', '"']) {
        return local_names.contains(&element.to_ascii_lowercase());
    }
    catalog.enum_type(element).is_some_and(|entry| {
        // A bare entry needs a declared schema to prove a qualified identity.
        catalog.declared_schema().is_some()
            || decoded_parts(element).len() == 1
            || decoded_parts(&entry.name).len() > 1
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
        finding.message = with_message(Some(message), std::mem::take(&mut finding.message));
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

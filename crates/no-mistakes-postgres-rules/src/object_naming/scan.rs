use super::compile::Compiled;
use super::name_flags::NameFlags;
use super::scan_name::NameCheck;
use no_mistakes_postgres_engine::{CatalogObjectRef, SchemaCatalog};
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::finding::{sort_findings, RuleFinding};

mod tables;

pub struct Evaluation {
    pub findings: Vec<RuleFinding>,
    pub used_plural_ignore_patterns: Vec<bool>,
}

pub(super) struct Scan<'a> {
    pub(super) compiled: &'a Compiled,
    pub(super) path: &'a str,
    pub(super) findings: Vec<(CatalogObjectRef, RuleFinding)>,
    pub(super) used_plural_ignore_patterns: Vec<bool>,
}

pub fn evaluate(catalog: &SchemaCatalog, compiled: &Compiled, path: &str) -> Evaluation {
    let pattern_count = compiled
        .plural
        .as_ref()
        .map_or(0, |plural| plural.ignore.len());
    let mut scan = Scan {
        compiled,
        path,
        findings: Vec::new(),
        used_plural_ignore_patterns: vec![false; pattern_count],
    };
    for table in catalog.logical_tables() {
        scan.table(table);
    }
    for function in catalog.functions() {
        let name = unqualified(&function.name);
        let object = CatalogObjectRef::Function(function.key.clone());
        scan.consider(named(
            "function",
            &name,
            object.clone(),
            None,
            NameFlags::tokens(),
        ));
        if function.returns_trigger || function.returns_event_trigger {
            scan.consider(named(
                "triggerFunction",
                &name,
                object,
                None,
                NameFlags::default(),
            ));
        }
    }
    for view in catalog.views() {
        let name = unqualified(&view.name);
        let (kind, object) = if view.materialized {
            (
                "materializedView",
                CatalogObjectRef::MaterializedView(view.name.clone()),
            )
        } else {
            ("view", CatalogObjectRef::View(view.name.clone()))
        };
        scan.consider(named(kind, &name, object, None, NameFlags::underscore()));
    }
    for enum_type in catalog.schema_enums() {
        let name = unqualified(&enum_type.name);
        scan.consider(named(
            "enum",
            &name,
            CatalogObjectRef::Enum(enum_type.name.clone()),
            None,
            NameFlags::enum_name(),
        ));
    }
    apply_message(
        compiled,
        scan.findings.iter_mut().map(|(_, finding)| finding),
    );
    let mut findings = compiled
        .allow
        .clone()
        .bind_catalog_columns(catalog)
        .apply_objects(path, scan.findings);
    sort_findings(&mut findings);
    Evaluation {
        findings,
        used_plural_ignore_patterns: scan.used_plural_ignore_patterns,
    }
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

fn named<'a>(
    kind: &'a str,
    name: &'a str,
    object: CatalogObjectRef,
    table: Option<&'a str>,
    flags: NameFlags,
) -> NameCheck<'a> {
    NameCheck {
        kind,
        name,
        object,
        table,
        flags,
    }
}

fn unqualified(name: &str) -> String {
    let last = last_identifier(name.trim());
    let Some(quoted) = last
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
    else {
        return last;
    };
    quoted.replace("\"\"", "\"")
}

fn last_identifier(name: &str) -> String {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut chars = name.chars().peekable();
    while let Some(character) = chars.next() {
        if quoted {
            current.push(character);
            if character == '"' && chars.next_if_eq(&'"').is_none() {
                quoted = false;
            } else if character == '"' {
                current.push('"');
            }
            continue;
        }
        if character == '"' {
            quoted = true;
            current.push(character);
            continue;
        }
        if character == '.' {
            parts.push(std::mem::take(&mut current));
            continue;
        }
        current.push(character);
    }
    parts.push(current);
    parts
        .into_iter()
        .rev()
        .find(|part| !part.trim().is_empty())
        .unwrap_or_default()
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests;

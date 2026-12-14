use super::{Compiled, RULE_ID};
use no_mistakes_postgres_engine::{
    catalog_finding, CatalogColumn, CatalogObjectRef, CatalogTable, SchemaCatalog, SchemaProvenance,
};
use no_mistakes_postgres_sql::decoded_parts;
use no_mistakes_rule_kernel::finding::{sort_findings, RuleFinding};

mod gap;
use gap::Gap;

const ADVICE: &str = "keep one source of truth: make status a GENERATED ALWAYS AS (...) STORED column computed from the timestamps, or, if rows return to earlier states, record each attempt or change in a history table";

pub fn evaluate(compiled: &Compiled, catalog: &SchemaCatalog) -> Vec<RuleFinding> {
    if compiled.lifecycle_verbs.is_empty() {
        return Vec::new();
    }
    let mut findings = Vec::new();
    let mut deferred = Vec::new();
    for table in catalog.logical_tables() {
        match table_evidence(catalog, compiled, table) {
            Some(TableEvidence::Known { status, timestamps }) => {
                let object = CatalogObjectRef::Table(table.name.clone());
                let finding = table_finding(compiled, &object, status, &timestamps);
                findings.push((object, finding));
            }
            Some(TableEvidence::Unresolved(_)) => {
                deferred.push(CatalogObjectRef::Table(table.name.clone()));
            }
            None => {}
        }
    }
    let mut findings = compiled
        .allow
        .clone()
        .bind_catalog_columns(catalog)
        .apply_objects_with_deferred(&compiled.schema_catalog_path, findings, &deferred);
    sort_findings(&mut findings);
    findings
}

fn table_finding(
    compiled: &Compiled,
    object: &CatalogObjectRef,
    status: &str,
    timestamps: &[&str],
) -> RuleFinding {
    let text = compiled
        .message
        .clone()
        .filter(|message| !message.trim().is_empty())
        .unwrap_or_else(|| {
            format!(
                "table stores status column {status} next to lifecycle timestamps {}; {ADVICE}",
                timestamps.join(", ")
            )
        });
    catalog_finding(RULE_ID, &compiled.schema_catalog_path, object, &text)
}

pub fn first_unknown_type(catalog: &SchemaCatalog, compiled: &Compiled) -> Option<String> {
    catalog
        .logical_tables()
        .filter_map(|table| match table_evidence(catalog, compiled, table) {
            Some(TableEvidence::Unresolved(origin)) => Some(origin),
            _ => None,
        })
        .min()
        .map(Gap::warning)
}

enum TableEvidence<'a> {
    Known {
        status: &'a str,
        timestamps: Vec<&'a str>,
    },
    Unresolved(Gap<'a>),
}

fn table_evidence<'a>(
    catalog: &'a SchemaCatalog,
    compiled: &Compiled,
    table: &'a CatalogTable,
) -> Option<TableEvidence<'a>> {
    let mut unresolved_status = None;
    let status = table
        .columns
        .iter()
        .filter(|column| {
            column.generated.is_none()
                && !is_array(&column.data_type)
                && compiled.status_columns.contains(&column.name)
                && !catalog
                    .shape_domain_storage(&table.name, &column.name)
                    .is_some_and(is_array)
        })
        .find(|column| {
            if let Some(origin) = unknown_status_type(column) {
                unresolved_status = unresolved_status
                    .into_iter()
                    .chain([Gap::Status(origin)])
                    .min();
                return false;
            }
            true
        });
    if status.is_none() && unresolved_status.is_none() {
        return None;
    }

    let mut timestamps = Vec::new();
    let mut unknown = Vec::new();
    for column in &table.columns {
        if !is_lifecycle(column, &compiled.lifecycle_verbs) {
            continue;
        }
        if let Some(origin) = Gap::storage(catalog, &table.name, column) {
            unknown.push(origin);
            continue;
        }
        let storage = catalog
            .shape_domain_storage(&table.name, &column.name)
            .unwrap_or(&column.data_type);
        if is_scalar_timestamp(storage) {
            timestamps.push(column.name.as_str());
        }
    }
    if timestamps.len() < compiled.min_lifecycle_columns {
        if timestamps.len() + unknown.len() < compiled.min_lifecycle_columns {
            return None;
        }
        return unknown
            .into_iter()
            .chain(unresolved_status.filter(|_| status.is_none()))
            .min()
            .map(TableEvidence::Unresolved);
    }
    match status {
        Some(status) => Some(TableEvidence::Known {
            status: &status.name,
            timestamps,
        }),
        None => unresolved_status.map(TableEvidence::Unresolved),
    }
}

fn unknown_status_type(column: &CatalogColumn) -> Option<&SchemaProvenance> {
    let uncertainty = column.type_uncertainty.as_ref()?;
    // A shadowing type can be a generated array only under an underscore name.
    if column.uncertain_type_owner()
        && decoded_parts(&column.data_type)
            .last()
            .is_none_or(|name| !name.starts_with('_'))
    {
        return None;
    }
    Some(&uncertainty.origin)
}

fn is_lifecycle(column: &CatalogColumn, verbs: &[String]) -> bool {
    if column.generated.is_some() || is_array(&column.data_type) {
        return false;
    }
    verbs.iter().any(|verb| {
        let exact = format!("{verb}_at");
        column.name == exact || column.name.ends_with(&format!("_{verb}_at"))
    })
}

pub(super) fn is_scalar_timestamp(data_type: &str) -> bool {
    let data_type = data_type.trim().to_ascii_lowercase();
    if is_array(&data_type) {
        return false;
    }
    let rest = if let Some(rest) = data_type.strip_prefix("timestamptz") {
        rest
    } else if let Some(rest) = data_type.strip_prefix("timestamp") {
        rest
    } else {
        return false;
    };
    let rest = match precision(rest.trim_start()) {
        Some(after) => after.trim_start(),
        None => rest.trim_start(),
    };
    rest.is_empty() || rest == "with time zone" || rest == "without time zone"
}

fn precision(rest: &str) -> Option<&str> {
    let rest = rest.strip_prefix('(')?;
    let (digits, after) = rest.split_once(')')?;
    digits
        .chars()
        .all(|character| character.is_ascii_digit())
        .then_some(after)
        .filter(|_| !digits.is_empty())
}

fn is_array(data_type: &str) -> bool {
    data_type.contains('[')
}

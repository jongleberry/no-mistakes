use super::super::compile::{Shape, TriggerNeed};
use super::super::scan::{report, shape_text};
use super::keys::unqualified;
use no_mistakes_postgres_engine::{
    CatalogObjectRef, CatalogTable, SchemaCatalog, TriggerEvent, TriggerTiming,
};
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) fn check_primary_key(
    findings: &mut Vec<RuleFinding>,
    path: &str,
    table: &CatalogTable,
    shape: &Shape,
    catalog: &SchemaCatalog,
    object: &CatalogObjectRef,
) -> bool {
    let Some(columns) = table
        .primary_key
        .as_ref()
        .filter(|columns| !columns.is_empty())
    else {
        if catalog.skipped().dropped_primary_key(&table.name) {
            return false;
        }
        findings.push(report(
            path,
            object,
            &shape_text(shape, "table has no primary key"),
        ));
        return false;
    };
    let mut deferred = false;
    for name in columns {
        let column = table.columns.iter().find(|column| column.name == *name);
        if column.is_none_or(|column| !type_allowed(column, &shape.primary_key_types, catalog)) {
            let data_type = column.map_or("", |column| column.data_type.as_str());
            findings.push(report(
                path,
                object,
                &shape_text(
                    shape,
                    &format!(
                        "primary key column {name} must be {}, found {data_type}",
                        primary_key_phrase(&shape.primary_key_types)
                    ),
                ),
            ));
        } else {
            deferred |= column.is_some_and(|column| column.type_uncertainty.is_some());
        }
    }
    deferred
}

fn type_allowed(
    column: &no_mistakes_postgres_engine::CatalogColumn,
    allowed: &[String],
    catalog: &SchemaCatalog,
) -> bool {
    if column.type_uncertainty.is_some() && !column.uncertain_type_owner() {
        return true;
    }
    allowed.iter().any(|kind| {
        if kind.eq_ignore_ascii_case("enum") {
            (column.uncertain_type_owner() && !column.data_type.ends_with("[]"))
                || is_enum(catalog, &column.data_type)
        } else {
            column.could_have_type(kind)
        }
    })
}

fn is_enum(catalog: &SchemaCatalog, data_type: &str) -> bool {
    let name = unqualified(data_type);
    catalog.enums().any(|enum_type| {
        unqualified(&enum_type.name).eq_ignore_ascii_case(&name)
            || enum_type.name.eq_ignore_ascii_case(data_type)
    })
}

fn primary_key_phrase(types: &[String]) -> String {
    types
        .iter()
        .map(|kind| {
            if kind.eq_ignore_ascii_case("enum") {
                "an enum".to_string()
            } else {
                kind.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" or ")
}

pub(super) fn trigger_label(trigger: &TriggerNeed) -> String {
    let timing = match trigger.timing {
        TriggerTiming::Before => "BEFORE",
        TriggerTiming::After => "AFTER",
        TriggerTiming::InsteadOf => "INSTEAD OF",
    };
    let events = trigger
        .events
        .iter()
        .map(|event| match event {
            TriggerEvent::Insert => "INSERT",
            TriggerEvent::Update => "UPDATE",
            TriggerEvent::Delete => "DELETE",
            TriggerEvent::Truncate => "TRUNCATE",
        })
        .collect::<Vec<_>>()
        .join(" OR ");
    let each = if trigger.for_each_row {
        "FOR EACH ROW"
    } else {
        "FOR EACH STATEMENT"
    };
    format!("{timing} {events} {each}")
}

pub(super) fn check_comment(findings: &mut Vec<RuleFinding>, ctx: &super::CheckContext<'_>) {
    if !ctx.shape.comment_reason_tokens.is_empty()
        && !ctx
            .table
            .comment
            .as_deref()
            .unwrap_or_default()
            .split_whitespace()
            .any(|word| {
                ctx.shape
                    .comment_reason_tokens
                    .iter()
                    .any(|token| token == word)
            })
    {
        findings.push(report(
            ctx.path,
            ctx.object,
            &shape_text(
                ctx.shape,
                &format!(
                    "add a table comment containing one of these reason tokens: {}",
                    ctx.shape.comment_reason_tokens.join(", "),
                ),
            ),
        ));
    }
}

use super::super::compile::{GeneratedFrom, Shape};
use super::super::expr::{expr_is_generated_from, parse_column_expression};
use super::super::scan::{report, shape_text};
use no_mistakes_postgres_engine::{CatalogColumn, CatalogObjectRef};
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) enum GeneratedCheck {
    Matches,
    NotGenerated,
    Mismatch(String),
    Unanalyzable(String),
}

pub(super) fn evaluate_generated_from(
    column: &CatalogColumn,
    expected: &GeneratedFrom,
) -> GeneratedCheck {
    match (column.generated, column.generated_expression.as_deref()) {
        (None, None) => GeneratedCheck::NotGenerated,
        (None, Some(_)) => {
            GeneratedCheck::Unanalyzable("missing generated storage kind".to_string())
        }
        (Some(_), None) => GeneratedCheck::Unanalyzable("missing generated expression".to_string()),
        (Some(_), Some(raw)) => match parse_column_expression(raw) {
            Ok(expr) => {
                if expr_is_generated_from(&expr, &expected.function, &expected.column) {
                    GeneratedCheck::Matches
                } else {
                    GeneratedCheck::Mismatch(raw.to_string())
                }
            }
            Err(error) => GeneratedCheck::Unanalyzable(format!("could not parse `{raw}`: {error}")),
        },
    }
}

pub(super) fn push_generated_from(
    findings: &mut Vec<RuleFinding>,
    path: &str,
    object: &CatalogObjectRef,
    shape: &Shape,
    name: &str,
    expected: &GeneratedFrom,
    column: &CatalogColumn,
) {
    match evaluate_generated_from(column, expected) {
        GeneratedCheck::Matches => {}
        GeneratedCheck::NotGenerated => findings.push(report(
            path,
            object,
            &shape_text(
                shape,
                &format!(
                    "column {name} must be generated as {}({})",
                    expected.function.display(),
                    expected.column
                ),
            ),
        )),
        GeneratedCheck::Mismatch(found) => findings.push(report(
            path,
            object,
            &shape_text(
                shape,
                &format!(
                    "column {name} must be generated as {}({}), found {found}",
                    expected.function.display(),
                    expected.column
                ),
            ),
        )),
        GeneratedCheck::Unanalyzable(reason) => findings.push(report(
            path,
            object,
            &shape_text(
                shape,
                &format!("column {name} generated expression is unanalyzable: {reason}"),
            ),
        )),
    }
}

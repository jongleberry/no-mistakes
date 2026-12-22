use super::super::compile::RequiredColumn;
use super::super::scan::{report, shape_text};
use super::{generated, keys, CheckContext};
use no_mistakes_postgres_sql::SchemaCoverageCategory as Category;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) fn check_named(
    findings: &mut Vec<RuleFinding>,
    ctx: &CheckContext<'_>,
    name: &str,
    required: &RequiredColumn,
) -> bool {
    let Some(column) = ctx.table.columns.iter().find(|column| column.name == name) else {
        if !ctx.catalog.skipped().has_column(&ctx.table.name, name) {
            findings.push(report(
                ctx.path,
                ctx.object,
                &shape_text(ctx.shape, &format!("missing required column {name}")),
            ));
        }
        return false;
    };
    let mut deferred_type = false;
    if let Some(expected) = &required.data_type {
        if !column.could_have_type(expected) {
            findings.push(report(
                ctx.path,
                ctx.object,
                &shape_text(
                    ctx.shape,
                    &format!(
                        "column {name} must be {expected}, found {}",
                        column.data_type
                    ),
                ),
            ));
        } else {
            deferred_type = column.type_uncertainty.is_some();
        }
    }
    keys::push_nullable(
        findings, ctx.path, ctx.object, ctx.shape, name, required, column,
    );
    if let Some(expected) = &required.generated_from {
        generated::push_generated_from(
            findings, ctx.path, ctx.object, ctx.shape, name, expected, column,
        );
    }
    if ctx
        .catalog
        .shape_category_known(&ctx.table.name, Category::Constraints)
        && !ctx
            .catalog
            .skipped()
            .dropped_foreign_key(&ctx.table.name, name)
    {
        keys::push_foreign_key(
            findings, ctx.path, ctx.table, ctx.object, ctx.shape, name, required,
        );
    }
    deferred_type
}

use super::super::compile::{NameTemplate, RequiredColumn};
use super::super::scan::{report, shape_text};
use super::generated::{evaluate_generated_from, GeneratedCheck};
use super::properties::{column_properties_match, column_scalar_properties_match};
use super::CheckContext;
use no_mistakes_rule_kernel::finding::RuleFinding;
use regex::Captures;

pub(super) fn expand_single(template: &NameTemplate, captures: &[Captures<'_>]) -> Vec<String> {
    if template.uses_captures() {
        captures
            .iter()
            .map(|caps| template.expand(Some(caps)))
            .collect()
    } else {
        vec![template.expand(None)]
    }
}

pub(super) fn expand_alternatives(
    templates: &[NameTemplate],
    captures: &[Captures<'_>],
) -> Vec<Vec<String>> {
    let uses_captures = templates.iter().any(NameTemplate::uses_captures);
    let expand_one = |caps: Option<&Captures<'_>>| {
        let mut names = Vec::new();
        for template in templates {
            let expanded = template.expand(caps);
            if !names.iter().any(|existing| existing == &expanded) {
                names.push(expanded);
            }
        }
        names
    };
    if uses_captures {
        captures.iter().map(|caps| expand_one(Some(caps))).collect()
    } else {
        vec![expand_one(None)]
    }
}

pub(super) fn check_matching(
    findings: &mut Vec<RuleFinding>,
    ctx: &CheckContext<'_>,
    required: &RequiredColumn,
    matches_name: impl Fn(&str) -> bool,
    missing_text: String,
) -> bool {
    let mut possible_match = false;
    let mut unanalyzable = Vec::new();
    let matched = ctx.table.columns.iter().any(|column| {
        if !matches_name(&column.name) || !column_properties_match(ctx.table, column, required) {
            return false;
        }
        if let Some(expected) = &required.generated_from {
            match evaluate_generated_from(column, expected) {
                GeneratedCheck::Matches => {}
                GeneratedCheck::Unanalyzable(reason) => {
                    unanalyzable.push((column.name.clone(), reason));
                    return false;
                }
                GeneratedCheck::NotGenerated | GeneratedCheck::Mismatch(_) => return false,
            }
        }
        if required.data_type.is_some() && column.type_uncertainty.is_some() {
            possible_match = true;
            return false;
        }
        true
    });
    if matched {
        return false;
    }
    if !unanalyzable.is_empty() {
        for (name, reason) in unanalyzable {
            findings.push(report(
                ctx.path,
                ctx.object,
                &shape_text(
                    ctx.shape,
                    &format!("column {name} generated expression is unanalyzable: {reason}"),
                ),
            ));
        }
        return false;
    }
    if possible_match {
        return true;
    }
    let skipped = ctx
        .catalog
        .skipped()
        .columns(&ctx.table.name)
        .is_some_and(|cols| cols.iter().any(|col| matches_name(col)));
    let dropped_fk = required.foreign_key.is_some()
        && ctx.table.columns.iter().any(|column| {
            matches_name(&column.name)
                && column_scalar_properties_match(column, required)
                && ctx
                    .catalog
                    .skipped()
                    .dropped_foreign_key(&ctx.table.name, &column.name)
        });
    if !skipped && !dropped_fk {
        findings.push(report(
            ctx.path,
            ctx.object,
            &shape_text(ctx.shape, &missing_text),
        ));
    }
    false
}

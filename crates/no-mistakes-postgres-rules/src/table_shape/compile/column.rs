use super::super::expr::parse_configured_function;
use super::super::{ColumnOptions, GeneratedFromOptions, RULE_ID};
use super::parse::{foreign_key_mode, parse_on_delete, present_type, regex_of};
use super::template::{parse_name_template, NameTemplate};
use super::types::{ColumnTarget, GeneratedFrom, RequiredColumn};
use anyhow::{bail, Result};
use regex::Regex;

pub(super) fn compile_column(
    column: &ColumnOptions,
    match_column_pattern: Option<&Regex>,
) -> Result<RequiredColumn> {
    let target = match (
        column.name.as_deref(),
        column.names.as_deref(),
        column.name_pattern.as_deref(),
    ) {
        (Some(name), None, None) if !name.trim().is_empty() => {
            ColumnTarget::Name(match match_column_pattern {
                Some(pattern) => parse_name_template("requiredColumns.name", name, Some(pattern))?,
                None => NameTemplate::literal(name),
            })
        }
        (None, Some(names), None) => {
            if names.is_empty() {
                bail!("{RULE_ID} option requiredColumns.names: must not be empty");
            }
            let templates = names
                .iter()
                .map(|name| {
                    parse_name_template("requiredColumns.names", name, match_column_pattern)
                })
                .collect::<Result<Vec<_>>>()?;
            ColumnTarget::Names(templates)
        }
        (None, None, Some(pattern)) if !pattern.trim().is_empty() => ColumnTarget::Pattern {
            regex: regex_of("namePattern", pattern)?,
            source: pattern.to_string(),
        },
        _ => bail!("{RULE_ID} option requiredColumns: exactly one of name, names, or namePattern"),
    };
    let references = match &column.references {
        Some(tables) if tables.is_empty() => {
            bail!("{RULE_ID} option references: must not be empty");
        }
        Some(tables) if tables.iter().any(|table| table.trim().is_empty()) => {
            bail!("{RULE_ID} option references: blank table");
        }
        Some(tables) => Some(tables.clone()),
        None => None,
    };
    let on_delete = column
        .on_delete
        .as_deref()
        .map(parse_on_delete)
        .transpose()?;
    let generated_from = column
        .generated_from
        .as_ref()
        .map(compile_generated_from)
        .transpose()?;
    Ok(RequiredColumn {
        target,
        data_type: present_type(column.data_type.as_deref())?,
        nullable: column.nullable,
        foreign_key: foreign_key_mode(
            column.foreign_key,
            on_delete.is_some() || references.is_some(),
        )?,
        on_delete,
        references,
        generated_from,
    })
}

fn compile_generated_from(generated: &GeneratedFromOptions) -> Result<GeneratedFrom> {
    let function = parse_configured_function("generatedFrom.function", &generated.function)?;
    if generated.column.trim().is_empty() {
        bail!("{RULE_ID} option generatedFrom.column: required");
    }
    Ok(GeneratedFrom {
        function,
        column: generated.column.clone(),
    })
}

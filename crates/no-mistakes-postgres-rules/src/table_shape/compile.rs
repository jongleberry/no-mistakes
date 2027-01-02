mod column;
mod parse;
mod template;
mod types;

use super::expr::parse_configured_function;
use super::{BannedOptions, Options, ShapeOptions, TriggerOptions, RULE_ID};
use anyhow::{bail, ensure, Result};
use column::compile_column;
use no_mistakes_postgres_engine::{require_catalog_path, AllowList, TriggerEvent};
use parse::{parse_events, parse_timing, regex_of};

pub(super) use template::NameTemplate;
pub use types::Compiled;
pub(super) use types::{Banned, ColumnTarget, GeneratedFrom, RequiredColumn, Shape, TriggerNeed};

pub fn compile(opts: &Options, message: Option<String>) -> Result<Compiled> {
    let source_mode = opts.mode == super::Mode::Source;
    super::source::validate(opts, source_mode)?;
    if !source_mode {
        require_catalog_path(RULE_ID, &opts.schema_catalog_path)?;
    }
    let mut names = Vec::new();
    let mut shapes = Vec::new();
    for shape in &opts.shapes {
        let name = shape.name.trim();
        if name.is_empty() {
            bail!("{RULE_ID} option name: required");
        }
        if names.iter().any(|existing: &String| existing == name) {
            bail!("{RULE_ID} option name: duplicate entry {name}");
        }
        names.push(name.to_string());
        shapes.push(compile_shape(shape, name)?);
    }
    let banned = opts
        .banned_table_patterns
        .iter()
        .map(compile_banned)
        .collect::<Result<Vec<_>>>()?;
    let usage_active = opts.report_unreferenced_objects || opts.report_write_only_columns;
    if usage_active {
        ensure!(
            !opts.sql_include.is_empty(),
            "{RULE_ID} option sqlInclude: select production SQL files"
        );
    }
    Ok(Compiled {
        source_mode,
        schema_catalog_path: opts.schema_catalog_path.clone(),
        shapes,
        sql_include: opts.sql_include.clone(),
        unreferenced: opts.report_unreferenced_objects,
        write_only: opts.report_write_only_columns,
        report_discriminant_triggers: opts.report_discriminant_triggers,
        report_duplicate_count_owners: opts.report_duplicate_count_owners,
        banned,
        allow: AllowList::compile(RULE_ID, opts.allow.clone())?,
        message,
    })
}

fn compile_shape(shape: &ShapeOptions, name: &str) -> Result<Shape> {
    if shape.table_pattern.trim().is_empty() {
        bail!("{RULE_ID} option tablePattern: required");
    }
    for kind in &shape.primary_key_types {
        if kind.trim().is_empty() {
            bail!("{RULE_ID} option primaryKeyTypes: empty string");
        }
    }
    if shape
        .match_columns
        .iter()
        .any(|column| column.trim().is_empty())
    {
        bail!("{RULE_ID} option matchColumns: blank column name");
    }
    if shape
        .comment_reason_tokens
        .iter()
        .any(|token| token.is_empty() || token.chars().any(char::is_whitespace))
    {
        bail!("{RULE_ID} option commentReasonTokens: expected a nonempty token without whitespace");
    }
    let match_column_pattern = match shape.match_column_pattern.as_deref() {
        Some(pattern) if pattern.trim().is_empty() => {
            bail!("{RULE_ID} option matchColumnPattern: required");
        }
        Some(pattern) => Some(regex_of("matchColumnPattern", pattern)?),
        None => None,
    };
    let match_primary_key_default_function = shape
        .match_primary_key_default_function
        .as_deref()
        .map(|raw| parse_configured_function("matchPrimaryKeyDefaultFunction", raw))
        .transpose()?;
    Ok(Shape {
        name: name.to_string(),
        table_pattern: regex_of("tablePattern", &shape.table_pattern)?,
        match_columns: shape.match_columns.clone(),
        columns: shape
            .required_columns
            .iter()
            .map(|column| compile_column(column, match_column_pattern.as_ref()))
            .collect::<Result<Vec<_>>>()?,
        match_column_pattern,
        match_primary_key_default_function,
        match_primary_key_column: shape.match_primary_key_column.clone(),
        allowed_types: super::source::types(&shape.allowed_types),
        forbidden_types: super::source::types(&shape.forbidden_types),
        stored_columns_only: shape.stored_columns_only,
        comment_reason_tokens: shape.comment_reason_tokens.clone(),
        match_default_only_range_partition: shape.match_default_only_range_partition,
        report_duplicate_column_sets: shape.report_duplicate_column_sets,
        primary_key_types: shape.primary_key_types.clone(),
        forbidden: shape.forbidden_columns.clone(),
        triggers: shape
            .required_triggers
            .iter()
            .map(compile_trigger)
            .collect::<Result<Vec<_>>>()?,
    })
}

fn compile_trigger(trigger: &TriggerOptions) -> Result<TriggerNeed> {
    if trigger.function.trim().is_empty() {
        bail!("{RULE_ID} option function: required");
    }
    let events = parse_events(trigger.events.as_deref())?;
    let for_each_row = trigger.for_each_row.unwrap_or(true);
    if for_each_row && events.contains(&TriggerEvent::Truncate) {
        bail!("{RULE_ID} option forEachRow: truncate triggers are FOR EACH STATEMENT");
    }
    Ok(TriggerNeed {
        function: super::name::normalize_function_name(&trigger.function),
        timing: parse_timing(trigger.timing.as_deref().unwrap_or("before"))?,
        events,
        for_each_row,
    })
}

fn compile_banned(banned: &BannedOptions) -> Result<Banned> {
    if banned.pattern.trim().is_empty() {
        bail!("{RULE_ID} option pattern: required");
    }
    if banned.message.trim().is_empty() {
        bail!("{RULE_ID} option message: required");
    }
    Ok(Banned {
        pattern: regex_of("pattern", &banned.pattern)?,
        source: banned.pattern.clone(),
        message: banned.message.clone(),
    })
}

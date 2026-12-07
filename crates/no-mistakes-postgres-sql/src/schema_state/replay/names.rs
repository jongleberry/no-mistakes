use super::resolve::schema_name_taken;
use crate::schema_state::{events::SqlSchemaCreateIndex, SchemaState};
use std::collections::BTreeSet;

pub(super) fn default_index_columns(index: &SqlSchemaCreateIndex) -> String {
    let mut occupied = BTreeSet::new();
    let parts: Vec<_> = index
        .keys
        .iter()
        .filter_map(|key| key.column.as_deref().or(key.inferred_name.as_deref()))
        .chain(index.include_columns.iter().map(String::as_str))
        .map(|base| {
            let name = allocate_name(base, |candidate| occupied.contains(candidate));
            occupied.insert(name.clone());
            name
        })
        .collect();
    parts.join("_")
}

pub(super) fn allocate_index_name(
    state: &SchemaState,
    ctx: &super::columns::ReplayContext,
    schema: &str,
    table: &str,
    index: &SqlSchemaCreateIndex,
) -> Option<String> {
    let columns = default_index_columns(index);
    let with_views = allocate_schema_name(
        state,
        Some(&ctx.views),
        schema,
        table,
        Some(&columns),
        "idx",
    );
    if ctx.views_may_have_cascaded {
        let without_views = allocate_schema_name(state, None, schema, table, Some(&columns), "idx");
        if with_views != without_views {
            return None;
        }
    }
    Some(with_views)
}

pub(super) fn allocate_schema_name(
    state: &SchemaState,
    views: Option<&BTreeSet<(String, String)>>,
    schema: &str,
    first: &str,
    second: Option<&str>,
    label: &str,
) -> String {
    allocate_generated_name(first, second, label, |candidate| {
        schema_name_taken(state, views, schema, candidate)
    })
}

pub(super) fn allocate_name(base: &str, mut taken: impl FnMut(&str) -> bool) -> String {
    std::iter::once(base.to_string())
        .chain((1usize..).map(|suffix| format!("{base}{suffix}")))
        .find(|candidate| !taken(candidate))
        .expect("name suffixes are unbounded")
}

pub(super) fn allocate_generated_name(
    first: &str,
    second: Option<&str>,
    label: &str,
    mut taken: impl FnMut(&str) -> bool,
) -> String {
    std::iter::once(label.to_owned())
        .chain((1usize..).map(|suffix| format!("{label}{suffix}")))
        .map(|label| generated_name(first, second, &label))
        .find(|candidate| !taken(candidate))
        .expect("name suffixes are unbounded")
}

fn generated_name(first: &str, second: Option<&str>, label: &str) -> String {
    let extra = label.len() + 1 + usize::from(second.is_some());
    let limit = 63 - extra;
    let mut first_len = first.len();
    let mut second_len = second.map_or(0, str::len);
    while first_len + second_len > limit {
        if first_len > second_len {
            first_len -= 1;
        } else {
            second_len -= 1;
        }
    }
    let first = &first[..first.floor_char_boundary(first_len)];
    second.map_or_else(
        || format!("{first}_{label}"),
        |second| {
            format!(
                "{first}_{}_{label}",
                &second[..second.floor_char_boundary(second_len)]
            )
        },
    )
}

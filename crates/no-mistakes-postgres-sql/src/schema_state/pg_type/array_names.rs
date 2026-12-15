use super::function::builtin_display_name;
use crate::schema_state::SqlQualifiedName;
use sqlparser::ast::{DataType, TypeModifier};

mod interval;

/// Whether PostgreSQL could generate an array type with this name for the element.
/// An independently declared type can have the same spelling.
pub fn may_name_generated_array(name: &str, element: &str) -> bool {
    let mut candidate = name;
    for rounds in 1.. {
        let Some(stem) = candidate.strip_prefix('_') else {
            break;
        };
        if matches_stem(stem, name.len(), element, rounds) {
            return true;
        }
        candidate = stem;
    }
    false
}

fn matches_stem(mut stem: &str, name_len: usize, element: &str, rounds: usize) -> bool {
    for remaining in (0..=rounds).rev() {
        let available = 63usize.saturating_sub(name_len - stem.len());
        if stem == clipped(element, available) {
            return true;
        }
        if remaining == 0 {
            break;
        }
        let Some((base, suffix)) = stem.rsplit_once('_') else {
            return false;
        };
        // A later relocation adds another underscore and can clip every
        // digit from a previous collision suffix at NAMEDATALEN - 1.
        let clipped_suffix = name_len == 63 && remaining > 1 && suffix.is_empty();
        if !clipped_suffix
            && (suffix.starts_with(['0', '+', '-']) || suffix.parse::<i32>().is_err())
        {
            return false;
        }
        stem = base;
    }
    false
}

fn clipped(name: &str, bytes: usize) -> &str {
    &name[..name.floor_char_boundary(bytes)]
}

// An unqualified spelling is only a candidate until replay resolves the search path.
pub(in crate::schema_state) fn catalog_array_display(
    data_type: &DataType,
    name: Option<&SqlQualifiedName>,
) -> Option<String> {
    // PostgreSQL has one array type per element regardless of dimension count.
    let mut data_type = data_type;
    while let Some(inner) = super::array_element(data_type) {
        data_type = inner;
    }
    let DataType::Custom(_, modifiers) = data_type else {
        return None;
    };
    let name = name?;
    if !name.name.starts_with('_')
        || name
            .schema
            .as_deref()
            .is_some_and(|schema| schema != "pg_catalog")
    {
        return None;
    }
    let physical = crate::migration::pg_catalog_type_alias(&name.name)?;
    let element = physical.strip_prefix("pg_catalog.")?.strip_suffix("[]")?;
    display_column(element, modifiers, true)
}

/// A column keeps its type modifiers, unlike a routine identity. Only
/// normalize explicitly qualified built-ins so user types keep their schema.
pub fn catalog_column_display(mut data_type: &DataType) -> Option<String> {
    let mut array = false;
    while let Some(inner) = super::array_element(data_type) {
        array = true;
        data_type = inner;
    }
    let DataType::Custom(name, modifiers) = data_type else {
        return None;
    };
    let [schema, base] = name.0.as_slice() else {
        return None;
    };
    if crate::idents::ident_key(schema.as_ident()?) != "pg_catalog" {
        return None;
    }
    let physical =
        crate::migration::pg_catalog_type_alias(&crate::idents::ident_key(base.as_ident()?))?;
    let base = physical.strip_prefix("pg_catalog.")?;
    display_column(
        base.trim_end_matches("[]"),
        modifiers,
        array || base.ends_with("[]"),
    )
}

fn display_column(element: &str, modifiers: &[TypeModifier], array: bool) -> Option<String> {
    let element = if element == "interval" {
        interval::display(modifiers)?
    } else {
        format_element(element, modifiers)
    };
    Some(if array {
        format!("{element}[]")
    } else {
        element
    })
}

fn format_element(element: &str, modifiers: &[TypeModifier]) -> String {
    let display = builtin_display_name(element);
    if modifiers.is_empty() {
        return match element {
            "bpchar" => "bpchar",
            "bit" => r#""bit""#,
            _ => display,
        }
        .to_owned();
    }
    let single_modifier = modifiers.len() == 1;
    let modifiers = modifiers
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(",");
    match element {
        "timestamp" | "timestamptz" | "time" | "timetz" => {
            let (base, zone) = display.split_once(' ').expect("temporal display name");
            // PostgreSQL clamps fractional seconds in column typmods.
            if let Ok(precision) = modifiers.parse::<u32>() {
                return format!("{base}({}) {zone}", precision.min(6));
            }
            format!("{base}({modifiers}) {zone}")
        }
        "numeric" if single_modifier => format!("numeric({modifiers},0)"),
        _ => format!("{display}({modifiers})"),
    }
}

//! Reject a key written twice in one JSONC mapping, as the YAML and JSON readers do.
use anyhow::Result;
use jsonc_parser::ast::Value;
use jsonc_parser::common::Ranged;
use std::collections::BTreeSet;
use std::path::Path;

pub(super) fn reject(source: &str, path: &Path) -> Result<()> {
    let options = super::jsonc_parse_options();
    let document = jsonc_parser::parse_to_ast(source, &Default::default(), &options)?;
    let Some((key, offset)) = document.value.as_ref().and_then(first_duplicate) else {
        return Ok(());
    };
    let line = source[..offset].matches('\n').count() + 1;
    anyhow::bail!(
        "{}:{line}: duplicate key `{key}`; only one of the values would apply, so keep one",
        path.display()
    )
}

fn first_duplicate<'a>(value: &'a Value<'_>) -> Option<(&'a str, usize)> {
    match value {
        Value::Object(object) => {
            let mut keys = BTreeSet::new();
            object.properties.iter().find_map(|property| {
                let key = property.name.as_str();
                if keys.insert(key) {
                    first_duplicate(&property.value)
                } else {
                    Some((key, property.name.start()))
                }
            })
        }
        Value::Array(array) => array.elements.iter().find_map(first_duplicate),
        _ => None,
    }
}

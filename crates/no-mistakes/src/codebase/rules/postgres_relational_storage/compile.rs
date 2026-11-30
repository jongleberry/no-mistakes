use super::{types::type_shape, ObjectEntry, Options, TypeEntry, RULE_ID};
use crate::codebase::postgres::{require_catalog_path, CatalogObjectRef};
use anyhow::{bail, Result};
use std::collections::BTreeSet;

#[derive(Debug)]
pub(in crate::codebase::rules) struct Compiled {
    pub(super) allowed: BTreeSet<String>,
    pub(super) encoded: BTreeSet<String>,
    pub(super) aliases: Vec<String>,
    pub(super) opaque_ids: Vec<String>,
    pub(super) opaque_json: Vec<String>,
    pub(super) message: Option<String>,
}

pub(in crate::codebase::rules) fn compile(
    options: &Options,
    message: Option<String>,
) -> Result<Compiled> {
    require_catalog_path(RULE_ID, &options.schema_catalog_path)?;
    Ok(Compiled {
        allowed: compile_types("allowedTypes", &options.allowed_types)?,
        encoded: compile_types("encodedIdTypes", &options.encoded_id_types)?,
        aliases: compile_objects("aliases", &options.aliases)?,
        opaque_ids: compile_objects("opaqueIds", &options.opaque_ids)?,
        opaque_json: compile_objects("opaqueJson", &options.opaque_json)?,
        message: message.filter(|text| !text.trim().is_empty()),
    })
}

fn compile_types(option: &str, entries: &[TypeEntry]) -> Result<BTreeSet<String>> {
    let mut names = BTreeSet::new();
    for entry in entries {
        let shape = type_shape(&entry.type_name);
        if shape.element.is_empty() || shape.depth != 0 {
            bail!(
                "{RULE_ID} option {option}: expected a scalar type, got {}",
                entry.type_name
            );
        }
        if entry.reason.trim().is_empty() {
            bail!(
                "{RULE_ID} option {option}: entry {} needs a reason",
                entry.type_name
            );
        }
        if !names.insert(shape.element) {
            bail!(
                "{RULE_ID} option {option}: duplicate entry {}",
                entry.type_name
            );
        }
    }
    Ok(names)
}

fn compile_objects(option: &str, entries: &[ObjectEntry]) -> Result<Vec<String>> {
    let mut seen = BTreeSet::new();
    let mut objects = Vec::new();
    for entry in entries {
        let object = entry.object.trim();
        if !matches!(
            object.parse::<CatalogObjectRef>(),
            Ok(CatalogObjectRef::Column { .. })
        ) {
            bail!(
                "{RULE_ID} option {option}: expected column:<table>.<column>, got {}",
                entry.object
            );
        }
        if entry.reason.trim().is_empty() {
            bail!("{RULE_ID} option {option}: entry {object} needs a reason");
        }
        if !seen.insert(object.to_string()) {
            bail!("{RULE_ID} option {option}: duplicate entry {object}");
        }
        objects.push(object.to_string());
    }
    Ok(objects)
}

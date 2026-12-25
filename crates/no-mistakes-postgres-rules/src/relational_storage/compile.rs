use super::{types::type_shape, ObjectEntry, Options, PatternEntry, TypeEntry, RULE_ID};
use anyhow::{bail, Result};
use no_mistakes_postgres_engine::{require_catalog_path, CatalogObjectRef};
use no_mistakes_rule_kernel::config_entries::ConfigEntries;
use regex::Regex;
use std::collections::BTreeSet;

#[derive(Debug)]
pub struct Compiled {
    pub(super) allowed: BTreeSet<String>,
    pub(super) encoded: BTreeSet<String>,
    pub(super) encoded_name_patterns: Vec<CompiledPattern>,
    pub(super) aliases: Vec<CompiledEntry>,
    pub(super) opaque_ids: Vec<CompiledEntry>,
    pub(super) opaque_json: Vec<CompiledEntry>,
    pub(super) check_json: bool,
    pub(super) check_shared_primary_keys: bool,
    pub(super) shared_primary_keys: Vec<CompiledEntry>,
    pub(super) check_composite_primary_keys: bool,
    pub(super) check_generated_composite_primary_keys: bool,
    pub(super) composite_primary_keys: Vec<CompiledEntry>,
    pub(super) message: Option<String>,
    pub(super) config: ConfigEntries,
}

impl Compiled {
    /// Report stale entries at their lines in the config.
    pub fn with_config_entries(self, config: ConfigEntries) -> Self {
        Self { config, ..self }
    }
}

#[derive(Debug)]
pub(super) struct CompiledPattern {
    pub(super) raw: String,
    pub(super) regex: Regex,
}

#[derive(Debug)]
pub(super) enum CompiledEntry {
    Exact(String),
    Pattern(CompiledPattern),
}

impl CompiledEntry {
    pub(super) fn matches_object(&self, object: &str) -> bool {
        match self {
            Self::Exact(exact) => exact == object,
            Self::Pattern(pattern) => pattern.regex.is_match(table_column_of(object)),
        }
    }

    pub(super) fn label(&self) -> &str {
        match self {
            Self::Exact(exact) => exact,
            Self::Pattern(pattern) => &pattern.raw,
        }
    }
}

pub(super) fn table_column_of(object: &str) -> &str {
    object.strip_prefix("column:").unwrap_or(object)
}

pub fn compile(options: &Options, message: Option<String>) -> Result<Compiled> {
    require_catalog_path(RULE_ID, &options.schema_catalog_path)?;
    if !options.check_json && !options.opaque_json.is_empty() {
        bail!("{RULE_ID} option opaqueJson: cannot be set when checkJson is false");
    }
    if !options.check_shared_primary_keys && !options.shared_primary_keys.is_empty() {
        bail!("{RULE_ID} option sharedPrimaryKeys: requires checkSharedPrimaryKeys: true");
    }
    if !options.check_composite_primary_keys && !options.composite_primary_keys.is_empty() {
        bail!("{RULE_ID} option compositePrimaryKeys: requires checkCompositePrimaryKeys: true");
    }
    if options.check_generated_composite_primary_keys && !options.check_composite_primary_keys {
        bail!("{RULE_ID} option checkGeneratedCompositePrimaryKeys: requires checkCompositePrimaryKeys: true");
    }
    Ok(Compiled {
        allowed: compile_types("allowedTypes", &options.allowed_types)?,
        encoded: compile_types("encodedIdTypes", &options.encoded_id_types)?,
        encoded_name_patterns: compile_patterns(
            "encodedIdNamePatterns",
            &options.encoded_id_name_patterns,
        )?,
        aliases: compile_entries("aliases", &options.aliases)?,
        opaque_ids: compile_entries("opaqueIds", &options.opaque_ids)?,
        opaque_json: compile_entries("opaqueJson", &options.opaque_json)?,
        check_json: options.check_json,
        check_shared_primary_keys: options.check_shared_primary_keys,
        shared_primary_keys: compile_entries("sharedPrimaryKeys", &options.shared_primary_keys)?,
        check_composite_primary_keys: options.check_composite_primary_keys,
        check_generated_composite_primary_keys: options.check_generated_composite_primary_keys,
        composite_primary_keys: compile_entries(
            "compositePrimaryKeys",
            &options.composite_primary_keys,
        )?,
        message: message.filter(|text| !text.trim().is_empty()),
        config: ConfigEntries::default(),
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
        let name = &entry.type_name;
        if entry.reason.trim().is_empty() {
            bail!("{RULE_ID} option {option}: entry {name} needs a reason");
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

fn compile_patterns(option: &str, entries: &[PatternEntry]) -> Result<Vec<CompiledPattern>> {
    let mut seen = BTreeSet::new();
    let mut compiled = Vec::new();
    for entry in entries {
        compiled.push(compile_pattern(
            option,
            &entry.pattern,
            &entry.reason,
            &mut seen,
        )?);
    }
    Ok(compiled)
}

fn compile_entries(option: &str, entries: &[ObjectEntry]) -> Result<Vec<CompiledEntry>> {
    let mut seen_objects = BTreeSet::new();
    let mut seen_patterns = BTreeSet::new();
    let mut compiled = Vec::new();
    for entry in entries {
        match (&entry.object, &entry.pattern) {
            (Some(_), Some(_)) => {
                bail!("{RULE_ID} option {option}: entry cannot set both object and pattern");
            }
            (None, None) => {
                bail!("{RULE_ID} option {option}: entry must set either object or pattern");
            }
            (Some(raw), None) => {
                let object = raw.trim();
                if !matches!(
                    object.parse::<CatalogObjectRef>(),
                    Ok(CatalogObjectRef::Column { .. })
                ) {
                    bail!("{RULE_ID} option {option}: expected column:<table>.<column>, got {raw}");
                }
                if entry.reason.trim().is_empty() {
                    bail!("{RULE_ID} option {option}: entry {object} needs a reason");
                }
                if !seen_objects.insert(object.to_string()) {
                    bail!("{RULE_ID} option {option}: duplicate entry {object}");
                }
                compiled.push(CompiledEntry::Exact(object.to_string()));
            }
            (None, Some(raw)) => {
                compiled.push(CompiledEntry::Pattern(compile_pattern(
                    option,
                    raw,
                    &entry.reason,
                    &mut seen_patterns,
                )?));
            }
        }
    }
    Ok(compiled)
}

fn compile_pattern(
    option: &str,
    raw: &str,
    reason: &str,
    seen: &mut BTreeSet<String>,
) -> Result<CompiledPattern> {
    if raw.trim().is_empty() {
        bail!("{RULE_ID} option {option}: empty pattern");
    }
    if reason.trim().is_empty() {
        bail!("{RULE_ID} option {option}: entry {raw} needs a reason");
    }
    if !seen.insert(raw.to_string()) {
        bail!("{RULE_ID} option {option}: duplicate entry {raw}");
    }
    let regex = Regex::new(raw).map_err(|error| {
        anyhow::anyhow!("{RULE_ID} option {option}: invalid regex {raw}: {error}")
    })?;
    Ok(CompiledPattern {
        raw: raw.to_string(),
        regex,
    })
}

use super::snapshot::Snapshot;
use anyhow::{bail, Result};
use std::collections::BTreeMap;

#[derive(Debug)]
pub struct UnsupportedSavedCatalog(String);

impl std::fmt::Display for UnsupportedSavedCatalog {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(formatter)
    }
}

impl std::error::Error for UnsupportedSavedCatalog {}

const HINT: &str = "generate the catalog with `no-mistakes postgres catalog`";

pub(super) fn jsonc_parse_options() -> jsonc_parser::ParseOptions {
    jsonc_parser::ParseOptions {
        allow_comments: true,
        allow_loose_object_property_names: false,
        allow_trailing_commas: false,
        allow_missing_commas: false,
        allow_single_quoted_strings: false,
        allow_hexadecimal_numbers: false,
        allow_unary_plus_numbers: false,
        allow_bare_decimal_point_numbers: false,
        allow_extended_string_escapes: false,
        allow_non_finite_numbers: false,
    }
}

/// Read the single catalog format that `no-mistakes postgres catalog` writes.
pub(super) fn parse_snapshot(
    path: &str,
    value: serde_json::Value,
    saved: bool,
) -> Result<Snapshot> {
    if value
        .get("formatVersion")
        .and_then(serde_json::Value::as_u64)
        != Some(2)
    {
        if saved {
            let schema = value
                .get("schema")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("public");
            return Err(UnsupportedSavedCatalog(format!(
                "schemaCatalogPath {path} must be a no-mistakes schema catalog with formatVersion 2; regenerate the catalog with `no-mistakes postgres catalog --connection-env DATABASE_URL --schema SCHEMA_NAME --coverage complete --output CATALOG_PATH`. Replace SCHEMA_NAME with {schema:?} and CATALOG_PATH with the path shown above"
            )).into());
        }
        bail!("schemaCatalogPath {path} must be a no-mistakes schema catalog with formatVersion 2; {HINT}");
    }
    let mut snapshot: Snapshot = serde_path_to_error::deserialize(value).map_err(|error| {
        let field = error.path().to_string();
        let message = error.inner();
        if field == "." {
            anyhow::anyhow!("schemaCatalogPath {path} has an invalid schema: {message}; {HINT}")
        } else {
            anyhow::anyhow!(
                "schemaCatalogPath {path} has an invalid schema: {field}: {message}; {HINT}"
            )
        }
    })?;
    for (table, definition) in &snapshot.tables {
        if definition
            .physical_partition
            .as_ref()
            .is_some_and(|partition| {
                partition.default_only == Some(false) && partition.default_leaf_only == Some(true)
            })
        {
            bail!("schemaCatalogPath {path} has contradictory partition flags for {table}: defaultLeafOnly requires defaultOnly; {HINT}");
        }
    }
    infer_legacy_default_leaf(&mut snapshot, path)?;
    Ok(snapshot)
}

pub(super) fn read_snapshot(
    root: &std::path::Path,
    raw_path: &str,
    sources: &dyn no_mistakes_ts_analysis::source_access::SourceAccess,
) -> Result<(
    std::path::PathBuf,
    Snapshot,
    super::locations::CatalogLocations,
)> {
    use anyhow::Context;
    let path = super::catalog_path(root, raw_path)?;
    let source = sources.read_path(&path).map_err(|error| {
        anyhow::anyhow!(
            "failed to read schemaCatalogPath {}: {error}",
            path.display()
        )
    })?;
    let parsed = jsonc_parser::parse_to_ast(
        &source,
        &jsonc_parser::CollectOptions::default(),
        &jsonc_parse_options(),
    )
    .with_context(|| format!("schemaCatalogPath {} is not valid JSONC", path.display()))?;
    let value = parsed
        .value
        .ok_or_else(|| anyhow::anyhow!("schemaCatalogPath {} is empty", path.display()))?;
    let locations = super::locations::catalog_locations(&value, &source);
    let snapshot = parse_snapshot(&path.display().to_string(), value.into(), true)?;
    Ok((path, snapshot, locations))
}

fn infer_legacy_default_leaf(snapshot: &mut Snapshot, path: &str) -> Result<()> {
    let schema = snapshot.schema.as_deref().unwrap_or("public");
    let identity = |name: &str| {
        let (owner, relation) = super::names::split_name(name);
        (owner.unwrap_or_else(|| schema.to_owned()), relation)
    };
    // Older catalogs counted direct children and could omit partitioned branches.
    let mut sole_leaf_children = BTreeMap::new();
    let mut explicit_claims = BTreeMap::new();
    for (name, table) in &snapshot.tables {
        if table
            .physical_partition
            .as_ref()
            .is_some_and(|partition| partition.default_leaf_only == Some(true))
        {
            explicit_claims.insert(identity(name), name.clone());
        }
    }
    for table in snapshot.tables.values() {
        if let Some(parent) = &table.partition_of {
            let is_leaf = if table.physical_partition.is_some()
                || table
                    .relation_kind
                    .eq_ignore_ascii_case("partitioned table")
            {
                Some(false)
            } else {
                table
                    .relation_kind
                    .eq_ignore_ascii_case("table")
                    .then_some(true)
            };
            sole_leaf_children
                .entry(identity(parent))
                .and_modify(|sole_leaf| *sole_leaf = Some(false))
                .or_insert(is_leaf);
        }
    }
    if let Some((_, name)) = explicit_claims
        .into_iter()
        .find(|(key, _)| matches!(sole_leaf_children.get(key), Some(Some(false))))
    {
        bail!("schemaCatalogPath {path} has defaultLeafOnly true for {name} contradicted by retained partition topology; {HINT}");
    }
    for (name, table) in &mut snapshot.tables {
        let Some(partition) = table.physical_partition.as_mut().filter(|partition| {
            partition.default_leaf_only.is_none() && partition.default_only == Some(true)
        }) else {
            continue;
        };
        let omitted = table.omitted_partition_leaves.unwrap_or_default();
        partition.default_leaf_only = match sole_leaf_children.get(&identity(name)) {
            Some(_) if omitted > 0 => Some(false),
            Some(sole_leaf) => *sole_leaf,
            None => (omitted > 1).then_some(false),
        };
    }
    Ok(())
}

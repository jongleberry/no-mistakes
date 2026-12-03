use super::snapshot::Snapshot;
use anyhow::{bail, Result};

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
        let hint = if saved {
            let schema = value
                .get("schema")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("public");
            let quote = |argument: &str| format!("'{}'", argument.replace('\'', "'\\''"));
            format!(
                "regenerate the catalog with `no-mistakes postgres catalog --connection-env DATABASE_URL --schema {} --coverage complete --output {}`",
                quote(schema),
                quote(path),
            )
        } else {
            HINT.to_owned()
        };
        bail!("schemaCatalogPath {path} must be a no-mistakes schema catalog with formatVersion 2; {hint}");
    }
    serde_path_to_error::deserialize(value).map_err(|error| {
        let field = error.path().to_string();
        let message = error.inner();
        if field == "." {
            anyhow::anyhow!("schemaCatalogPath {path} has an invalid schema: {message}; {HINT}")
        } else {
            anyhow::anyhow!(
                "schemaCatalogPath {path} has an invalid schema: {field}: {message}; {HINT}"
            )
        }
    })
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

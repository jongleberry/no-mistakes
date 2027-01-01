use super::{parse_jsonc_body, RawEntry};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct RawPackage {
    name: String,
    #[serde(default)]
    versions: Vec<String>,
    #[serde(default)]
    license: Option<String>,
}

const EXPECTED: &str = "expected the object output of `pnpm licenses list --json`";

pub(super) fn parse(source: &str) -> Result<Vec<RawEntry>, (usize, String)> {
    let parsed_value = parse_jsonc_body(source, "could not parse pnpm licenses JSON")
        .map_err(|(line, msg)| (line, format!("{msg}; {EXPECTED}.")))?;
    let grouped: BTreeMap<String, Vec<RawPackage>> =
        serde_json::from_value(parsed_value).map_err(|error| {
            (
                1,
                format!("could not parse pnpm licenses JSON ({error}); {EXPECTED}."),
            )
        })?;
    let mut entries = Vec::new();
    for (group_license, group_entries) in grouped {
        for entry in group_entries {
            entries.push(RawEntry {
                name: entry.name,
                versions: entry.versions,
                raw_license: entry.license.unwrap_or_else(|| group_license.clone()),
            });
        }
    }
    Ok(entries)
}

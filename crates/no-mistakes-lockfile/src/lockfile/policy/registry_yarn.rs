use super::{classify_non_registry_specifier, strip_bom, NonRegistryResolution};
use crate::lockfile::js_resolution::{
    has_scheme_prefix, is_bare_protocol, split_package_specifier,
};
use crate::lockfile::yarn::classic::parse_classic_entries;

pub fn check_yarn_registry_resolutions(
    content: &str,
) -> Result<Vec<NonRegistryResolution>, String> {
    let body = strip_bom(content);
    if body.contains("__metadata:") {
        check_berry(body)
    } else {
        check_classic(body)
    }
}

fn check_berry(content: &str) -> Result<Vec<NonRegistryResolution>, String> {
    let root: serde_yaml::Value =
        serde_yaml::from_str(content).map_err(|error| format!("could not be parsed: {error}"))?;
    let Some(map) = root.as_mapping() else {
        return Err("must be a YAML mapping".to_owned());
    };
    let mut saw_metadata = false;
    let mut findings = Vec::new();
    for (key, value) in map {
        let Some(key_str) = key.as_str().filter(|s| !s.is_empty()) else {
            return Err("contains an invalid entry key".to_owned());
        };
        if key_str == "__metadata" {
            if !value.is_mapping() {
                return Err("has non-mapping `__metadata` entry".to_owned());
            }
            saw_metadata = true;
            continue;
        }
        if !value.is_mapping() {
            return Err(format!("has non-mapping entry `{key_str}`"));
        }
        let resolution = match value.get("resolution") {
            None => None,
            Some(val) => Some(
                val.as_str()
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| format!("has invalid `resolution` in entry `{key_str}`"))?,
            ),
        };
        let source = resolution.unwrap_or_else(|| key_str.split(", ").next().unwrap_or(key_str));
        let (package, reference) = match split_package_specifier(source) {
            Some((name, reference)) => (name.to_owned(), reference),
            None if is_bare_protocol(source) => (
                key_str.split(", ").next().unwrap_or(key_str).to_owned(),
                source,
            ),
            None => {
                return Err(format!(
                    "has unrecognized resolution `{source}` in entry `{key_str}`"
                ))
            }
        };
        if let Some(reason) = classify_non_registry_specifier(reference) {
            findings.push(NonRegistryResolution { package, reason });
        }
    }
    if !saw_metadata {
        return Err("is missing `__metadata` entry".to_owned());
    }
    Ok(findings)
}

fn check_classic(content: &str) -> Result<Vec<NonRegistryResolution>, String> {
    let entries = parse_classic_entries(content)
        .map_err(|_| "could not be parsed as Yarn Classic lockfile".to_owned())?;
    let mut findings = Vec::new();
    for entry in entries {
        let first = entry
            .header
            .split_once(", ")
            .map_or(entry.header.as_str(), |(first, _)| first)
            .trim_matches('"');
        let header_ref = match split_package_specifier(first) {
            Some((_, reference)) => reference,
            None if is_bare_protocol(first) => first,
            None => return Err(format!("has unrecognized entry header `{}`", entry.header)),
        };
        if !entry.resolved.is_empty() && !has_scheme_prefix(&entry.resolved) {
            return Err(format!(
                "has unrecognized `resolved` `{}` in entry `{}`",
                entry.resolved, entry.header
            ));
        }
        let reason = classify_non_registry_specifier(header_ref).or_else(|| {
            (!entry.resolved.is_empty())
                .then(|| classify_non_registry_specifier(&entry.resolved))
                .flatten()
        });
        if let Some(reason) = reason {
            let package = if entry.version.is_empty() {
                entry.name
            } else {
                format!("{}@{}", entry.name, entry.version)
            };
            findings.push(NonRegistryResolution { package, reason });
        }
    }
    Ok(findings)
}

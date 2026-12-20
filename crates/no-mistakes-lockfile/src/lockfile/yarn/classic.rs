//! Yarn Classic v1 uses a bespoke indentation-based non-YAML format with no
//! maintained Rust grammar crate in this workspace (`docs/why.md#parse-with-a-library`).

use super::super::js_resolution::classify_classic;
use super::{extract_yarn_name, ResolvedPackage, YarnValidationError};

pub(in crate::lockfile) struct ClassicEntry {
    pub(in crate::lockfile) name: String,
    pub(in crate::lockfile) header: String,
    pub(in crate::lockfile) version: String,
    pub(in crate::lockfile) resolved: String,
    integrity: String,
}

pub(in crate::lockfile) fn parse_classic_inner(
    content: &str,
    strict: bool,
) -> Result<Vec<ResolvedPackage>, YarnValidationError> {
    parse_classic_raw(content, strict).map(|entries| {
        entries
            .into_iter()
            .map(|entry| {
                let kind = classify_classic(&entry.header, &entry.resolved);
                let fingerprint = if entry.integrity.is_empty() {
                    entry.resolved
                } else {
                    entry.integrity
                };
                ResolvedPackage {
                    name: entry.name,
                    version: entry.version,
                    fingerprint,
                    kind,
                }
            })
            .collect()
    })
}

pub(in crate::lockfile) fn parse_classic_entries(
    content: &str,
) -> Result<Vec<ClassicEntry>, YarnValidationError> {
    parse_classic_raw(content, true)
}

fn parse_classic_raw(
    content: &str,
    strict: bool,
) -> Result<Vec<ClassicEntry>, YarnValidationError> {
    let mut result = Vec::new();
    let mut saw_yarn_header = false;
    let mut current: Option<(String, String)> = None;
    let mut current_version = String::new();
    let mut current_integrity = String::new();
    let mut current_resolved = String::new();

    for raw_line in content.lines() {
        let line = raw_line.trim_end_matches('\r');
        let trimmed_start = line.trim_start();
        if trimmed_start.is_empty() || trimmed_start.starts_with('#') {
            saw_yarn_header |= trimmed_start.starts_with("# yarn lockfile");
            continue;
        }
        if !line.starts_with(' ') && !line.starts_with('\t') {
            if let Some((name, header)) = current.take() {
                result.push(finish_classic_entry(
                    name,
                    header,
                    &mut current_version,
                    &mut current_integrity,
                    &mut current_resolved,
                    strict,
                )?);
            }
            let trimmed_end = line.trim_end();
            let header = match trimmed_end.strip_suffix(':') {
                Some(header) => header.trim_matches('"'),
                None if strict => return Err(YarnValidationError::Malformed),
                None => trimmed_end.trim_matches('"'),
            };
            let name = extract_classic_name(header);
            if strict && name.is_empty() {
                return Err(YarnValidationError::Malformed);
            }
            current = Some((name, header.to_string()));
        } else {
            if strict && current.is_none() {
                return Err(YarnValidationError::Malformed);
            }
            let trimmed = line.trim();
            if let Some(ver) = trimmed.strip_prefix("version ") {
                current_version = ver.trim_matches('"').to_string();
            } else if let Some(res) = trimmed.strip_prefix("resolved ") {
                current_resolved = res.trim_matches('"').to_string();
            } else if let Some(int) = trimmed.strip_prefix("integrity ") {
                current_integrity = int.trim_matches('"').to_string();
            }
        }
    }
    if let Some((name, header)) = current {
        result.push(finish_classic_entry(
            name,
            header,
            &mut current_version,
            &mut current_integrity,
            &mut current_resolved,
            strict,
        )?);
    }
    if strict && result.is_empty() && !saw_yarn_header {
        return Err(YarnValidationError::Malformed);
    }
    Ok(result)
}

fn finish_classic_entry(
    name: String,
    header: String,
    version: &mut String,
    integrity: &mut String,
    resolved: &mut String,
    strict: bool,
) -> Result<ClassicEntry, YarnValidationError> {
    let entry = ClassicEntry {
        name,
        header,
        version: std::mem::take(version),
        resolved: std::mem::take(resolved),
        integrity: std::mem::take(integrity),
    };
    if strict && entry.version.is_empty() && entry.resolved.is_empty() && entry.integrity.is_empty()
    {
        return Err(YarnValidationError::Malformed);
    }
    Ok(entry)
}

pub(super) fn extract_classic_name(header: &str) -> String {
    let first = header.split_once(", ").map_or(header, |(h, _)| h);
    extract_yarn_name(first.trim_matches('"'))
}

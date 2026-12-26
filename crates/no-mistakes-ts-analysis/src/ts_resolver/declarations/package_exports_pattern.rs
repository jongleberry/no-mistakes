//! One `*` in a `package.json` `exports` key, substituted into each target.
use super::Target;
use serde_json::{Map, Value};

pub(super) struct Selection<'a> {
    pub(super) value: &'a Value,
    pub(super) capture: Option<String>,
}

pub(super) fn exact(value: &Value) -> Selection<'_> {
    Selection {
        value,
        capture: None,
    }
}

/// Longest prefix wins, then the pattern name. A target without one `*` is skipped.
pub(super) fn pattern_export<'a>(map: &'a Map<String, Value>, key: &str) -> Option<Selection<'a>> {
    let mut best: Option<(&str, &Value, String)> = None;
    for (pattern, value) in map {
        let Some((capture, star)) = matched(pattern, key) else {
            continue;
        };
        if !value_stars(value) {
            continue;
        }
        let replace = best.as_ref().is_none_or(|(prior, _, _)| {
            star > star_at(prior) || (star == star_at(prior) && pattern.as_str() < *prior)
        });
        if replace {
            best = Some((pattern.as_str(), value, capture));
        }
    }
    best.map(|(_, value, capture)| Selection {
        value,
        capture: Some(capture),
    })
}

/// Files that `exports` names for `subpath` under any condition, and `Err` when a
/// target cannot be read. There is none when no key offers the path or its value is
/// `null`. An exact key wins, then the longest one before the `*`.
pub(in super::super) fn subpath_files(exports: &Value, subpath: &str) -> Result<Vec<String>, ()> {
    let key = format!("./{subpath}");
    let mut files = Vec::new();
    if subpath.is_empty() {
        // A bare export or condition map is shorthand for the "." entry.
        if let Some(map) = exports
            .as_object()
            .filter(|m| m.keys().any(|key| key.starts_with('.')))
        {
            if let Some(root) = map.get(".") {
                collect_files(root, &str::to_owned, &mut files)?;
            }
        } else {
            collect_files(exports, &str::to_owned, &mut files)?;
        }
        return Ok(files);
    }
    let Some(map) = exports.as_object() else {
        return Ok(files);
    };
    if let Some(value) = map.get(&key) {
        collect_files(value, &str::to_owned, &mut files)?;
        return Ok(files);
    }
    let best = map
        .iter()
        .filter_map(|(pattern, value)| {
            // `"./lib/": "./src/"` means `"./lib/*": "./src/*"`.
            let star = if pattern.ends_with('/') { "*" } else { "" };
            let (capture, before_star) = matched_export(&format!("{pattern}{star}"), &key)?;
            Some((before_star, pattern.len(), star, capture, value))
        })
        .max_by_key(|(before_star, length, ..)| (*before_star, *length));
    if let Some((_, _, star, capture, value)) = best {
        let file_for = |target: &str| format!("{target}{star}").replace('*', &capture);
        collect_files(value, &file_for, &mut files)?;
    }
    Ok(files)
}

fn collect_files(
    value: &Value,
    file_for: &dyn Fn(&str) -> String,
    files: &mut Vec<String>,
) -> Result<(), ()> {
    match value {
        Value::Null => {}
        Value::String(target) => files.push(file_for(target)),
        Value::Object(conditions) => {
            for value in conditions.values() {
                collect_files(value, file_for, files)?;
            }
        }
        _ => return Err(()),
    }
    Ok(())
}

/// Subpath whose `*` capture makes `template` equal `file` (`./shape.ts`).
pub(super) fn subpath_for_file(pattern_key: &str, template: &str, file: &str) -> Option<String> {
    let (capture, _) = matched(template, file)?;
    if pattern_key.matches('*').count() != 1 {
        return None;
    }
    let sub_key = pattern_key.replacen('*', &capture, 1);
    matched(pattern_key, &sub_key)?;
    Some(
        sub_key
            .strip_prefix("./")
            .unwrap_or(sub_key.as_str())
            .to_string(),
    )
}

pub(super) fn apply_capture(targets: &mut [Target], capture: Option<&str>) -> Result<(), ()> {
    let Some(capture) = capture else {
        return Ok(());
    };
    for target in targets {
        if target.path.matches('*').count() != 1 {
            return Err(());
        }
        target.path = target.path.replacen('*', capture, 1);
    }
    Ok(())
}

fn matched(pattern: &str, key: &str) -> Option<(String, usize)> {
    matched_export(pattern, key).filter(|(capture, _)| !capture.is_empty())
}

/// TypeScript allows an empty substitution for an installed package lookup.
fn matched_export(pattern: &str, key: &str) -> Option<(String, usize)> {
    let star = pattern.find('*')?;
    if pattern[star + 1..].contains('*') {
        return None;
    }
    let capture = key
        .strip_prefix(&pattern[..star])?
        .strip_suffix(&pattern[star + 1..])?;
    capture_ok(capture).then(|| (capture.to_string(), star))
}

fn star_at(pattern: &str) -> usize {
    pattern.find('*').unwrap_or(0)
}

fn capture_ok(capture: &str) -> bool {
    !capture.starts_with(['/', '\\']) && !capture.split(['/', '\\']).any(|part| part == "..")
}

fn value_stars(value: &Value) -> bool {
    let mut saw = false;
    stars(value, &mut saw) && saw
}

fn stars(value: &Value, saw: &mut bool) -> bool {
    match value {
        Value::String(text) => {
            *saw = true;
            text.matches('*').count() == 1
        }
        Value::Object(map) => map.values().all(|item| stars(item, saw)),
        Value::Array(_) => false,
        _ => true,
    }
}

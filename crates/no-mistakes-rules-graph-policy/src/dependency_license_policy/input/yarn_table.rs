use super::{optional_version, RawEntry};
use serde_json::Value;

pub(super) fn parse(source: &str) -> Result<Vec<RawEntry>, (usize, String)> {
    let body = source.strip_prefix('\u{FEFF}').unwrap_or(source);
    let mut saw_table = false;
    let mut entries = Vec::new();
    for (idx, raw_line) in body.lines().enumerate() {
        let line_no = idx + 1;
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") {
            continue;
        }
        let value: Value = serde_json::from_str(trimmed).map_err(|error| {
            (
                line_no,
                format!("could not parse Yarn licenses NDJSON ({error}); expected output of `yarn licenses list --json`."),
            )
        })?;
        let Some(kind) = value.get("type").and_then(Value::as_str) else {
            return Err((
                line_no,
                "could not parse Yarn licenses NDJSON (line is missing string `type`).".to_owned(),
            ));
        };
        match kind {
            "info" | "warning" | "activityStart" | "activityTick" | "activityEnd" => {}
            "progressStart" | "progressTick" | "progressFinish" => {}
            "error" => {
                let msg = value
                    .get("data")
                    .and_then(Value::as_str)
                    .unwrap_or("Yarn reported an error")
                    .trim_end_matches('.');
                return Err((
                    line_no,
                    format!("Yarn licenses report contains error: {msg}."),
                ));
            }
            "table" => {
                saw_table = true;
                parse_table(line_no, value.get("data"), &mut entries)?;
            }
            other => {
                return Err((
                    line_no,
                    format!(
                        "could not parse Yarn licenses NDJSON (unexpected event type `{other}`)."
                    ),
                ));
            }
        }
    }
    if !saw_table {
        return Err((
            1,
            "could not parse Yarn licenses NDJSON (missing `table` record); expected output of `yarn licenses list --json`.".to_owned(),
        ));
    }
    Ok(entries)
}

fn parse_table(
    line_no: usize,
    data: Option<&Value>,
    entries: &mut Vec<RawEntry>,
) -> Result<(), (usize, String)> {
    let Some(data) = data.and_then(Value::as_object) else {
        return Err((
            line_no,
            "could not parse Yarn licenses NDJSON (`table.data` must be an object).".to_owned(),
        ));
    };
    let Some(head) = data.get("head").and_then(Value::as_array) else {
        return Err((
            line_no,
            "could not parse Yarn licenses NDJSON (`table.data.head` must be an array).".to_owned(),
        ));
    };
    let Some(body) = data.get("body").and_then(Value::as_array) else {
        return Err((
            line_no,
            "could not parse Yarn licenses NDJSON (`table.data.body` must be an array).".to_owned(),
        ));
    };
    let col = |target: &str| {
        head.iter().position(|item| {
            item.as_str()
                .is_some_and(|name| name.eq_ignore_ascii_case(target))
        })
    };
    let Some(name_col) = col("name") else {
        return Err((
            line_no,
            "could not parse Yarn licenses NDJSON (`table.data.head` is missing `name` column)."
                .to_owned(),
        ));
    };
    let Some(license_col) = col("license") else {
        return Err((
            line_no,
            "could not parse Yarn licenses NDJSON (`table.data.head` is missing `license` column)."
                .to_owned(),
        ));
    };
    let version_col = col("version");
    for (row_idx, row_val) in body.iter().enumerate() {
        let Some(row) = row_val.as_array() else {
            return Err((
                line_no,
                format!("could not parse Yarn licenses NDJSON (row {row_idx} must be an array)."),
            ));
        };
        let Some(raw_name) = row
            .get(name_col)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            return Err((
                line_no,
                format!(
                    "could not parse Yarn licenses NDJSON (row {row_idx} has no package name)."
                ),
            ));
        };
        let (name, versions) = match version_col {
            Some(vc) => {
                let ver = optional_version(row.get(vc), || {
                    format!("could not parse Yarn licenses NDJSON (row {row_idx})")
                })
                .map_err(|(_, detail)| (line_no, detail))?;
                (raw_name.to_owned(), ver)
            }
            None => split_name_version(raw_name),
        };
        let raw_license = row
            .get(license_col)
            .and_then(Value::as_str)
            .map(|s| s.trim().to_owned())
            .unwrap_or_default();
        entries.push(RawEntry {
            name,
            versions,
            raw_license,
        });
    }
    Ok(())
}

fn split_name_version(raw: &str) -> (String, Vec<String>) {
    let at_pos = if let Some(rest) = raw.strip_prefix('@') {
        rest.find('@').map(|pos| pos + 1)
    } else {
        raw.find('@')
    };
    match at_pos {
        Some(pos) if pos + 1 < raw.len() => {
            (raw[..pos].to_owned(), vec![raw[pos + 1..].to_owned()])
        }
        _ => (raw.to_owned(), Vec::new()),
    }
}

use serde_yaml::{Mapping, Value};
use std::collections::BTreeMap;

const MAX_MATRIX_ROWS: usize = 512;

pub(super) fn expand_matrix(job: &Mapping) -> Result<Vec<BTreeMap<String, Value>>, String> {
    let Some(strategy) = job.get("strategy").and_then(Value::as_mapping) else {
        return Err("`strategy.matrix` is missing or not a static mapping".into());
    };
    if strategy.contains_key("<<") {
        return Err("`strategy` uses a YAML merge key".into());
    }
    let Some(matrix) = strategy.get("matrix").and_then(Value::as_mapping) else {
        return Err("`strategy.matrix` is missing or not a static mapping".into());
    };
    if matrix.contains_key("<<") {
        return Err("`strategy.matrix` uses a YAML merge key".into());
    }
    let mut rows = base_matrix_rows(matrix)?;
    apply_excludes(&mut rows, matrix.get("exclude"))?;
    apply_includes(&mut rows, matrix.get("include"))?;
    if rows.is_empty() {
        return Err("`strategy.matrix` produces no combinations".into());
    }
    Ok(rows)
}

pub(super) fn unoverwritten_base_rows(
    job: &Mapping,
    referenced_roots: &[&str],
) -> Option<Vec<BTreeMap<String, Value>>> {
    let strategy = job.get("strategy").and_then(Value::as_mapping)?;
    let matrix = (!strategy.contains_key("<<"))
        .then(|| strategy.get("matrix").and_then(Value::as_mapping))??;
    if matrix.contains_key("<<") || matrix.contains_key("exclude") {
        return None;
    }
    if let Some(include) = matrix.get("include") {
        let touches = include.as_sequence()?.iter().any(|item| {
            item.as_mapping().is_none_or(|map| {
                map.keys().any(|k| {
                    k.as_str().is_none_or(|n| referenced_roots.iter().any(|r| r.eq_ignore_ascii_case(n)))
                })
            })
        });
        if touches {
            return None;
        }
    }
    base_matrix_rows(matrix).ok().filter(|rows| !rows.is_empty())
}

fn base_matrix_rows(matrix: &Mapping) -> Result<Vec<BTreeMap<String, Value>>, String> {
    let mut axes: Vec<(&str, &[Value])> = Vec::new();
    for (key, value) in matrix {
        let Some(name) = key.as_str() else {
            return Err("`strategy.matrix` has a non-string key".into());
        };
        if matches!(name, "include" | "exclude") {
            continue;
        }
        let Some(items) = value.as_sequence() else {
            return Err(format!("`strategy.matrix.{name}` is not a static sequence"));
        };
        axes.push((name, items));
    }
    if axes.is_empty() {
        return Ok(Vec::new());
    }
    let mut rows = vec![BTreeMap::new()];
    for (name, items) in axes {
        if rows.len().saturating_mul(items.len()) > MAX_MATRIX_ROWS {
            return Err("`strategy.matrix` exceeds static expansion limit".into());
        }
        let key = name.to_ascii_lowercase();
        let mut next = Vec::with_capacity(rows.len() * items.len());
        for row in &rows {
            for item in items {
                let mut cloned = row.clone();
                cloned.insert(key.clone(), item.clone());
                next.push(cloned);
            }
        }
        rows = next;
    }
    Ok(rows)
}

fn apply_excludes(
    rows: &mut Vec<BTreeMap<String, Value>>,
    exclude: Option<&Value>,
) -> Result<(), String> {
    let Some(exclude) = exclude else {
        return Ok(());
    };
    let Some(items) = exclude.as_sequence() else {
        return Err("`strategy.matrix.exclude` is not a static sequence".into());
    };
    for item in items {
        let Some(entry) = item.as_mapping() else {
            return Err("`strategy.matrix.exclude` contains a non-mapping entry".into());
        };
        let mut pairs = Vec::with_capacity(entry.len());
        for (k, v) in entry {
            let Some(key) = k.as_str() else {
                return Err("`strategy.matrix.exclude` has a non-string key".into());
            };
            pairs.push((key.to_ascii_lowercase(), v));
        }
        let mut kept = Vec::with_capacity(rows.len());
        for row in rows.drain(..) {
            if !entry_matches_row(&row, &pairs, false)? {
                kept.push(row);
            }
        }
        *rows = kept;
    }
    Ok(())
}

fn entry_matches_row(
    row: &BTreeMap<String, Value>,
    pairs: &[(String, &Value)],
    allow_missing: bool,
) -> Result<bool, String> {
    let mut dynamic = false;
    for (k, v) in pairs {
        match row.get(k.as_str()) {
            None if allow_missing => {}
            None => return Ok(false),
            Some(existing) if value_has_expression(existing) || value_has_expression(v) => {
                dynamic = true;
            }
            Some(existing) if existing != *v => return Ok(false),
            Some(_) => {}
        }
    }
    if dynamic {
        let kind = if allow_missing { "include" } else { "exclude" };
        return Err(format!("`strategy.matrix.{kind}` compares a dynamic matrix value"));
    }
    Ok(true)
}

fn value_has_expression(value: &Value) -> bool {
    match value {
        Value::String(text) => text.contains("${{"),
        Value::Sequence(items) => items.iter().any(value_has_expression),
        Value::Mapping(map) => map.iter().any(|(_, v)| value_has_expression(v)),
        _ => false,
    }
}

fn apply_includes(
    rows: &mut Vec<BTreeMap<String, Value>>,
    include: Option<&Value>,
) -> Result<(), String> {
    let Some(include) = include else {
        return Ok(());
    };
    let Some(items) = include.as_sequence() else {
        return Err("`strategy.matrix.include` is not a static sequence".into());
    };
    let originals = rows.clone();
    let mut appended = Vec::new();
    for item in items {
        let Some(entry) = item.as_mapping() else {
            return Err("`strategy.matrix.include` contains a non-mapping entry".into());
        };
        let mut pairs = Vec::with_capacity(entry.len());
        for (k, v) in entry {
            let Some(key) = k.as_str() else {
                return Err("`strategy.matrix.include` has a non-string key".into());
            };
            pairs.push((key.to_ascii_lowercase(), v));
        }
        let mut matched = false;
        for (orig, row) in originals.iter().zip(rows.iter_mut()) {
            if entry_matches_row(orig, &pairs, true)? {
                matched = true;
                for (k, v) in &pairs {
                    row.insert(k.clone(), (*v).clone());
                }
            }
        }
        if !matched {
            if rows.len() + appended.len() >= MAX_MATRIX_ROWS {
                return Err("`strategy.matrix` exceeds static expansion limit".into());
            }
            let added = pairs.into_iter().map(|(k, v)| (k, v.clone())).collect();
            appended.push(added);
        }
    }
    rows.extend(appended);
    Ok(())
}

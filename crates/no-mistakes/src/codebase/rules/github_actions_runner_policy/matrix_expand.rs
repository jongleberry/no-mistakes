use serde_yaml::{Mapping, Value};
use std::collections::BTreeMap;

const MAX_MATRIX_ROWS: usize = 512;

pub(super) fn expand_matrix(job: &Mapping) -> Result<Vec<BTreeMap<String, Value>>, String> {
    let missing = "`strategy.matrix` is missing or not a static mapping";
    let strategy = job.get("strategy").and_then(Value::as_mapping).ok_or(missing)?;
    if strategy.contains_key("<<") {
        return Err("`strategy` uses a YAML merge key".into());
    }
    let matrix = strategy.get("matrix").and_then(Value::as_mapping).ok_or(missing)?;
    if matrix.contains_key("<<") {
        return Err("`strategy.matrix` uses a YAML merge key".into());
    }
    let mut rows = base_matrix_rows(matrix)?;
    apply_excludes(&mut rows, matrix.get("exclude"))?;
    apply_includes(&mut rows, matrix.get("include"))?;
    (!rows.is_empty())
        .then_some(rows)
        .ok_or_else(|| "`strategy.matrix` produces no combinations".into())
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
                map.contains_key("<<")
                    || map.keys().any(|k| {
                        k.as_str()
                            .is_none_or(|n| referenced_roots.iter().any(|r| r.eq_ignore_ascii_case(n)))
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

fn matrix_entry_pairs<'a>(item: &'a Value, kind: &str) -> Result<Vec<(String, &'a Value)>, String> {
    let entry = item
        .as_mapping()
        .ok_or_else(|| format!("`strategy.matrix.{kind}` contains a non-mapping entry"))?;
    if entry.contains_key("<<") {
        return Err(format!("`strategy.matrix.{kind}` uses a YAML merge key"));
    }
    entry
        .iter()
        .map(|(k, v)| {
            let key = k.as_str().ok_or_else(|| format!("`strategy.matrix.{kind}` has a non-string key"))?;
            Ok((key.to_ascii_lowercase(), v))
        })
        .collect()
}

fn apply_excludes(rows: &mut Vec<BTreeMap<String, Value>>, exclude: Option<&Value>) -> Result<(), String> {
    let Some(exclude) = exclude else {
        return Ok(());
    };
    let items = exclude.as_sequence().ok_or("`strategy.matrix.exclude` is not a static sequence")?;
    for item in items {
        let pairs = matrix_entry_pairs(item, "exclude")?;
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
    let mut uncertain = None;
    for (k, v) in pairs {
        match row.get(k.as_str()) {
            None if allow_missing => {}
            None => return Ok(false),
            Some(existing) => match comparison_uncertainty(existing).or_else(|| comparison_uncertainty(v)) {
                Some(reason) => { uncertain.get_or_insert(reason); }
                None if !values_equal(existing, v) => return Ok(false),
                None => {}
            },
        }
    }
    if let Some(reason) = uncertain {
        let kind = if allow_missing { "include" } else { "exclude" };
        return Err(format!("`strategy.matrix.{kind}` compares {reason}"));
    }
    Ok(true)
}

fn values_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64().zip(y.as_f64()).is_some_and(|(fx, fy)| fx == fy),
        (Value::Sequence(x), Value::Sequence(y)) => x.len() == y.len() && x.iter().zip(y).all(|(l, r)| values_equal(l, r)),
        (Value::Mapping(x), Value::Mapping(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|yv| values_equal(v, yv)))
        }
        _ => a == b,
    }
}

fn comparison_uncertainty(value: &Value) -> Option<&'static str> {
    match value {
        Value::String(text) => text.contains("${{").then_some("a dynamic matrix value"),
        Value::Sequence(items) => items.iter().find_map(comparison_uncertainty),
        Value::Mapping(map) if map.contains_key("<<") => Some("a YAML merge key"),
        Value::Mapping(map) => map.values().find_map(comparison_uncertainty),
        Value::Tagged(tag) => comparison_uncertainty(&tag.value),
        _ => None,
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
        let pairs = matrix_entry_pairs(item, "include")?;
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

use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

pub(super) fn compact_warnings(map: &mut Map<String, Value>) {
    let Some(warnings) = map.get("warnings").and_then(Value::as_array) else {
        return;
    };
    let mut counts: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    let templates: Vec<Option<(String, String)>> = warnings
        .iter()
        .map(|w| {
            warning_template(w).inspect(|(k, t)| {
                *counts
                    .entry(k.clone())
                    .or_default()
                    .entry(t.clone())
                    .or_insert(0) += 1;
            })
        })
        .collect();
    let mut dictionary = BTreeMap::new();
    for (kind, entries) in counts {
        if let Some((best, count)) = entries
            .into_iter()
            .max_by(|(a_tpl, a_cnt), (b_tpl, b_cnt)| {
                a_cnt.cmp(b_cnt).then_with(|| b_tpl.cmp(a_tpl))
            })
        {
            if count >= 2 {
                dictionary.insert(kind, best);
            }
        }
    }
    if dictionary.is_empty() {
        return;
    }
    if let Some(warnings_mut) = map.get_mut("warnings").and_then(Value::as_array_mut) {
        for (warning, tpl) in warnings_mut.iter_mut().zip(templates) {
            if let (Some((kind, candidate)), Some(obj)) = (tpl, warning.as_object_mut()) {
                if dictionary.get(&kind) == Some(&candidate) {
                    obj.remove("message");
                }
            }
        }
    }
    map.insert("messages".to_string(), json!(dictionary));
}

pub(super) fn warning_template(warning: &Value) -> Option<(String, String)> {
    let obj = warning.as_object()?;
    let kind = obj.get("type")?.as_str()?;
    let message = obj.get("message")?.as_str()?;
    let file = obj.get("file")?.as_str()?;
    if message.contains("{file}") || message.contains("{line}") {
        return None;
    }
    let mut tpl = if file.is_empty() {
        message.to_string()
    } else {
        message.replace(file, "{file}")
    };
    let line = obj.get("line").and_then(Value::as_u64);
    if let Some(n) = line {
        tpl = tpl.replace(&format!("line {n}"), "line {line}");
    }
    let expanded = expand_warning_template(&tpl, file, line);
    (expanded == message).then(|| (kind.to_string(), tpl))
}

pub(super) fn expand_warning_template(template: &str, file: &str, line: Option<u64>) -> String {
    let out = if file.is_empty() {
        template.to_string()
    } else {
        template.replace("{file}", file)
    };
    match line {
        Some(n) => out.replace("line {line}", &format!("line {n}")),
        None => out,
    }
}

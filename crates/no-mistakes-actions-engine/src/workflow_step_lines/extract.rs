use super::{Field, Job, Step};
use crate::yaml_document::Document;

pub fn walk_steps(source: &str, action: bool) -> Vec<Job> {
    let Some(doc) = Document::parse_with_scalars(source) else {
        return Vec::new();
    };
    let Some(&root) = doc.roots().first() else {
        return Vec::new();
    };
    if action {
        let steps = doc
            .field(root, "runs")
            .filter(|&runs| !doc.is_alias(runs))
            .and_then(|runs| doc.field(runs, "steps"))
            .map(|steps_node| collect_steps(&doc, steps_node))
            .unwrap_or_default();
        if steps.is_empty() {
            return Vec::new();
        }
        return vec![Job {
            name: "(composite)".to_string(),
            steps,
        }];
    }
    let Some(jobs_val) = doc.field(root, "jobs").filter(|&id| !doc.is_alias(id)) else {
        return Vec::new();
    };
    let Some(entries) = doc.mapping(jobs_val) else {
        return Vec::new();
    };
    let mut jobs = Vec::new();
    for pair in entries.as_chunks::<2>().0 {
        let Some(name) = doc.key(pair[0]) else {
            continue;
        };
        let steps = (!doc.is_alias(pair[1]))
            .then(|| doc.field(pair[1], "steps"))
            .flatten()
            .map(|steps_node| collect_steps(&doc, steps_node))
            .unwrap_or_default();
        jobs.push(Job {
            name: name.to_string(),
            steps,
        });
    }
    jobs
}

fn collect_steps(doc: &Document, steps_node: usize) -> Vec<Step> {
    if doc.is_alias(steps_node) {
        return Vec::new();
    }
    let Some(items) = doc.sequence(steps_node) else {
        return Vec::new();
    };
    items
        .iter()
        .map(|&item_id| build_step(doc, item_id))
        .collect()
}

fn build_step(doc: &Document, item_id: usize) -> Step {
    let step_line = doc.nodes[item_id].line;
    let mut fields = Vec::new();
    let mut inputs = Vec::new();
    if doc.is_alias(item_id) {
        return Step {
            line: step_line,
            fields,
            inputs,
        };
    }
    let Some(entries) = doc.mapping(item_id) else {
        return Step {
            line: step_line,
            fields,
            inputs,
        };
    };
    let step_block = !doc.nodes[item_id].flow;
    for pair in entries.as_chunks::<2>().0 {
        let Some(name) = doc.key(pair[0]) else {
            continue;
        };
        let key_line = doc.nodes[pair[0]].line;
        if name == "with" {
            fields.push(Field {
                name: "with".to_string(),
                line: key_line,
                value_line: key_line,
                value: String::new(),
                block_key: step_block,
            });
            collect_with(doc, pair[1], step_block, &mut inputs);
            continue;
        }
        push_field(doc, name, key_line, pair[1], step_block, &mut fields);
    }
    Step {
        line: step_line,
        fields,
        inputs,
    }
}

fn collect_with(doc: &Document, with_id: usize, step_block: bool, fields: &mut Vec<Field>) {
    let alias_line = doc.is_alias(with_id).then(|| doc.nodes[with_id].line);
    if step_block && alias_line.is_some() {
        return;
    }
    let Some(entries) = doc.mapping(with_id) else {
        return;
    };
    let with_block = alias_line.is_none() && !doc.nodes[with_id].flow;
    let start = fields.len();
    for pair in entries.as_chunks::<2>().0 {
        let Some(name) = doc.key(pair[0]) else {
            continue;
        };
        let key_line = alias_line.unwrap_or(doc.nodes[pair[0]].line);
        push_field(doc, name, key_line, pair[1], with_block, fields);
    }
    if let Some(line) = alias_line {
        for field in &mut fields[start..] {
            field.value_line = line;
        }
    }
}

fn push_field(
    doc: &Document,
    name: &str,
    key_line: usize,
    val_id: usize,
    block_key: bool,
    fields: &mut Vec<Field>,
) {
    if let Some((value_line, value)) = extract_value(doc, key_line, val_id, block_key, name) {
        fields.push(Field {
            name: name.to_string(),
            line: key_line,
            value_line,
            value,
            block_key,
        });
    } else if block_key && !matches!(name, "path" | "key" | "restore-keys") {
        fields.push(Field {
            name: name.to_string(),
            line: key_line,
            value_line: key_line,
            value: String::new(),
            block_key,
        });
    }
}

fn extract_value(
    doc: &Document,
    key_line: usize,
    val_id: usize,
    block_key: bool,
    name: &str,
) -> Option<(usize, String)> {
    let alias = doc.is_alias(val_id);
    if alias && block_key && !matches!(name, "key" | "restore-keys") {
        return None;
    }
    if let Some(text) = doc.scalar_or_primitive(val_id) {
        let value = if doc
            .resolved(val_id)
            .scalar_style
            .is_some_and(|s| s.is_literal() || s.is_folded())
        {
            text.trim_end_matches('\n').to_string()
        } else {
            text.to_string()
        };
        return Some((key_line, value));
    }
    if alias && name != "restore-keys" {
        return None;
    }
    let items = doc.sequence(val_id)?;
    let first_line = if alias || doc.nodes[val_id].flow {
        key_line
    } else {
        items
            .first()
            .and_then(|&id| doc.node_line(id))
            .unwrap_or(key_line)
    };
    let parts: Vec<&str> = items
        .iter()
        .filter_map(|&id| doc.scalar(id))
        .filter(|text| !text.is_empty())
        .collect();
    (!parts.is_empty()).then(|| (first_line, parts.join("\n")))
}

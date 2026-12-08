use crate::codebase::yaml_document::Document;
use serde_yaml::Value;

pub(super) struct IgnoreEntry {
    pub(super) line: usize,
    pub(super) pattern: String,
    pub(super) case_insensitive: bool,
    pub(super) invalid_shape: bool,
}

pub(super) fn rule_directories(value: &Value) -> Vec<String> {
    match value.get("ruleDirs") {
        Some(Value::String(dir)) => vec![dir.clone()],
        Some(Value::Sequence(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    }
}

pub(super) fn rule_ids<'a>(documents: impl IntoIterator<Item = (usize, &'a Value)>) -> Vec<String> {
    let mut ids = Vec::new();
    for (_, value) in documents {
        match value {
            Value::Sequence(items) => {
                for item in items {
                    if let Some(id) = item.get("id").and_then(Value::as_str) {
                        ids.push(id.to_string());
                    }
                }
            }
            Value::Mapping(_) => {
                if let Some(id) = value.get("id").and_then(Value::as_str) {
                    ids.push(id.to_string());
                }
            }
            _ => {}
        }
    }
    ids
}

pub(super) fn ignores_all<'a>(
    documents: impl IntoIterator<Item = (usize, &'a Value)>,
    source: &str,
) -> Vec<IgnoreEntry> {
    let doc = Document::parse_lenient(source);
    let mut entries = Vec::new();
    for (doc_index, value) in documents {
        let root = doc.roots().get(doc_index).copied();
        match value {
            Value::Sequence(items) => {
                let nodes = root.and_then(|id| doc.sequence(id));
                for (index, item) in items.iter().enumerate() {
                    let node = nodes.and_then(|list| list.get(index).copied());
                    collect_rule(item, &doc, node, &mut entries);
                }
            }
            Value::Mapping(_) => collect_rule(value, &doc, root, &mut entries),
            _ => {}
        }
    }
    entries
}

fn collect_rule(value: &Value, doc: &Document, node: Option<usize>, out: &mut Vec<IgnoreEntry>) {
    let Some(ignores) = value.get("ignores") else {
        return;
    };
    let pair = node.and_then(|id| doc.field_pair_merged(id, "ignores"));
    let alias_line = node
        .filter(|&id| doc.is_alias(id))
        .or_else(|| pair.map(|(_, val)| val).filter(|&id| doc.is_alias(id)))
        .map(|id| doc.nodes[id].line);
    let Some(items) = ignores.as_sequence() else {
        let line = alias_line
            .or_else(|| pair.map(|(key, _)| doc.nodes[key].line))
            .unwrap_or(1);
        out.push(invalid(line, String::new(), false));
        return;
    };
    let item_nodes = pair.and_then(|(_, val)| doc.sequence(val));
    for (index, item) in items.iter().enumerate() {
        let item_node = item_nodes.and_then(|list| list.get(index).copied());
        out.push(entry(item, doc, item_node, alias_line));
    }
}

fn entry(
    item: &Value,
    doc: &Document,
    node: Option<usize>,
    alias_line: Option<usize>,
) -> IgnoreEntry {
    let line = alias_line
        .or_else(|| node.and_then(|id| doc.node_line(id)))
        .unwrap_or(1);
    match item {
        Value::String(pattern) => IgnoreEntry {
            line,
            pattern: pattern.clone(),
            case_insensitive: false,
            invalid_shape: false,
        },
        Value::Mapping(_) => mapping_entry(
            item,
            doc,
            node,
            line,
            alias_line.is_some() || node.is_some_and(|id| doc.is_alias(id)),
        ),
        _ => invalid(line, String::new(), false),
    }
}

fn mapping_entry(
    item: &Value,
    doc: &Document,
    node: Option<usize>,
    fallback_line: usize,
    from_alias: bool,
) -> IgnoreEntry {
    let pattern = item
        .get("glob")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let case_insensitive = item
        .get("caseInsensitive")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let glob = node
        .filter(|_| !from_alias)
        .and_then(|id| doc.field_pair_merged(id, "glob"));
    let line = glob
        .and_then(|(key, value)| doc.node_line(if pattern.is_empty() { key } else { value }))
        .unwrap_or(fallback_line);
    if pattern.is_empty() {
        return invalid(line, pattern, case_insensitive);
    }
    IgnoreEntry {
        line,
        pattern,
        case_insensitive,
        invalid_shape: false,
    }
}

fn invalid(line: usize, pattern: String, case_insensitive: bool) -> IgnoreEntry {
    IgnoreEntry {
        line,
        pattern,
        case_insensitive,
        invalid_shape: true,
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "entries_tests.rs"]
mod tests;

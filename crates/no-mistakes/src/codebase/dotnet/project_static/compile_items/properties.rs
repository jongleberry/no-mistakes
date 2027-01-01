use super::Node;
use std::collections::BTreeMap;

pub(super) fn record(
    properties: &mut BTreeMap<String, String>,
    item: Node<'_, '_>,
    uncertain: bool,
) {
    let name = item.tag_name().name().trim().to_ascii_lowercase();
    if name.is_empty() {
        return;
    }
    let text = item.text().unwrap_or("").trim();
    // Preserve inherited exclusions in the usual append form.
    if !uncertain && name == "defaultitemexcludes" {
        // The first append refers to an empty value, not to itself.
        properties.entry(name.clone()).or_default();
        let expanded = expand_known(text, properties).unwrap_or_else(|| text.to_owned());
        properties.insert(name, expanded);
        return;
    }
    if uncertain || has_expression(text) {
        properties.remove(&name);
        return;
    }
    properties.insert(name, text.to_string());
}

pub(super) fn attribute_list(
    item: Node<'_, '_>,
    name: &str,
    properties: &BTreeMap<String, String>,
) -> Option<String> {
    let raw = super::attribute(item, name)?;
    Some(expand_known(raw, properties).unwrap_or_else(|| raw.to_string()))
}

pub(super) fn expand_known(value: &str, properties: &BTreeMap<String, String>) -> Option<String> {
    if value.contains("@(") || value.contains("%(") {
        return None;
    }
    let mut current = value.to_string();
    let mut cursor = 0;
    let mut substitutions = 0;
    loop {
        let Some(relative) = current[cursor..].find("$(") else {
            return Some(current);
        };
        let start = cursor + relative;
        let rest = &current[start + 2..];
        let end = rest.find(')')?;
        let raw_name = &rest[..end];
        if raw_name.contains("$(") {
            cursor = start + 2;
            continue;
        }
        let name = raw_name.trim().to_ascii_lowercase();
        if name.is_empty() || name.contains('$') {
            return None;
        }
        let Some(replacement) = properties.get(&name) else {
            cursor = start + 2 + end + 1;
            continue;
        };
        if substitutions >= 8 {
            return None;
        }
        let mut next = String::with_capacity(current.len() + replacement.len());
        next.push_str(&current[..start]);
        next.push_str(replacement);
        next.push_str(&rest[end + 1..]);
        current = next;
        cursor = start;
        substitutions += 1;
    }
}

fn has_expression(value: &str) -> bool {
    value.contains("$(") || value.contains("@(") || value.contains("%(")
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "properties_tests.rs"]
mod tests;

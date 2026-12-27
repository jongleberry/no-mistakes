use super::{Location, Origin, Shape};
use crate::test_no_duplicate_bodies::native::CsharpUsings;
use tree_sitter::{Node, Parser};

pub fn is_native_retry_source(path: &std::path::Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    name == "nextest.toml"
        || name.ends_with(".nextest.toml")
        || path.extension().and_then(|e| e.to_str()) == Some("cs")
}

pub fn collect(path: &std::path::Path, source: &str) -> Result<Vec<Location>, String> {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if name == "nextest.toml" || name.ends_with(".nextest.toml") {
        return collect_nextest(source);
    }
    if path.extension().and_then(|e| e.to_str()) == Some("cs") {
        return collect_nunit(source);
    }
    Ok(Vec::new())
}

fn collect_nextest(source: &str) -> Result<Vec<Location>, String> {
    let doc: toml::Value =
        toml::from_str(source).map_err(|err| format!("failed to parse nextest.toml: {err}"))?;
    let mut locations = Vec::new();
    let Some(profiles) = doc.get("profile").and_then(toml::Value::as_table) else {
        return Ok(locations);
    };
    for (profile_name, profile_val) in profiles {
        let Some(table) = profile_val.as_table() else {
            continue;
        };
        if let Some(retries) = table.get("retries") {
            let count = retries_count(retries);
            let line = find_retries_line(source, &format!("[profile.{profile_name}]"), 0);
            locations.push(make_location(Shape::Retry("nextest.retries", count), line));
        }
        if let Some(overrides) = table.get("overrides").and_then(toml::Value::as_array) {
            let section = format!("[[profile.{profile_name}.overrides]]");
            let mut search_from = 0;
            for item in overrides {
                if let Some(retries) = item.as_table().and_then(|t| t.get("retries")) {
                    let count = retries_count(retries);
                    let line = find_retries_line(source, &section, search_from);
                    search_from = line;
                    locations.push(make_location(Shape::Retry("nextest.retries", count), line));
                }
            }
        }
    }
    Ok(locations)
}

fn retries_count(val: &toml::Value) -> Option<u64> {
    match val {
        toml::Value::Integer(n) if *n >= 0 => Some(*n as u64),
        toml::Value::Table(t) => t
            .get("count")
            .and_then(toml::Value::as_integer)
            .filter(|n| *n >= 0)
            .map(|n| n as u64),
        _ => None,
    }
}

fn find_retries_line(source: &str, section_header: &str, start_line: usize) -> usize {
    let mut in_section = false;
    for (idx, line) in source.lines().enumerate().skip(start_line) {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_section = trimmed == section_header;
            continue;
        }
        if in_section && trimmed.starts_with("retries") {
            if let Some((_, _)) = trimmed.split_once('=') {
                return idx + 1;
            }
        }
    }
    1
}

fn collect_nunit(source: &str) -> Result<Vec<Location>, String> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_c_sharp::LANGUAGE.into())
        .expect("compatible C# grammar");
    let tree = parser
        .parse(source, None)
        .ok_or_else(|| "failed to parse C# file".to_string())?;
    if tree.root_node().has_error() {
        return Err("incomplete or invalid C# syntax tree".to_string());
    }
    let mut usings = CsharpUsings::default();
    let mut locations = Vec::new();
    walk_nunit(tree.root_node(), source, &mut usings, &mut locations);
    locations.sort_by_key(|loc| loc.line);
    Ok(locations)
}

fn walk_nunit(
    node: Node<'_>,
    source: &str,
    usings: &mut CsharpUsings,
    locations: &mut Vec<Location>,
) {
    let mark = usings.enter_if_scope(node, source);
    if node.kind() == "attribute" {
        if let Some(raw) = node
            .child_by_field_name("name")
            .and_then(|n| source.get(n.byte_range()))
        {
            let targets = usings.resolve_attr(raw);
            if targets.iter().any(|t| t == "NUnit.Framework.Retry") {
                let count = first_attr_int(node, source);
                locations.push(make_location(
                    Shape::Retry("nunit.Retry", count),
                    node.start_position().row + 1,
                ));
            }
        }
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        walk_nunit(child, source, usings, locations);
    }
    usings.leave_if_scope(mark);
}

fn first_attr_int(attr: Node<'_>, source: &str) -> Option<u64> {
    let mut c = attr.walk();
    let args = attr
        .named_children(&mut c)
        .find(|n| n.kind() == "attribute_argument_list")?;
    let mut ac = args.walk();
    let first = args
        .named_children(&mut ac)
        .find(|n| n.kind() == "attribute_argument")?;
    let expr = first.named_child(0)?;
    if expr.kind() != "integer_literal" {
        return None;
    }
    source
        .get(expr.byte_range())?
        .replace('_', "")
        .parse::<u64>()
        .ok()
}

pub fn make_location(shape: Shape, line: usize) -> Location {
    Location {
        shape,
        line: line.max(1),
        project: None,
        origin: Origin::Settings,
        playwright_candidates: Vec::new(),
        playwright_import: None,
        playwright_binding: None,
        playwright_wrappers: Vec::new(),
        malformed_playwright_fixture: None,
        resolved_playwright_exports: Vec::new(),
        unresolved_reason: None,
        settings_import: None,
        factory: None,
        resolved_projects: None,
    }
}

#[cfg(test)]
#[path = "native_tests.rs"]
mod tests;

use super::catalogs::insert_unique;
use anyhow::{ensure, Context, Result};
use roxmltree::{Document, Node, ParsingOptions};
use std::collections::BTreeMap;

const MAX_CONTAINERS: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum PlistValue {
    Dict(BTreeMap<String, PlistValue>),
    Array(Vec<PlistValue>),
    String(String),
    Integer(String),
    Real(String),
    Bool(bool),
    Date(String),
    Data(String),
}

pub(super) fn entries(source: &str) -> Result<BTreeMap<String, PlistValue>> {
    let options = ParsingOptions {
        allow_dtd: true,
        ..ParsingOptions::default()
    };
    let document =
        Document::parse_with_options(source, options).context("invalid stringsdict XML")?;
    let root = document.root_element();
    ensure!(root.has_tag_name("plist"), "expected a plist root element");
    if let Some(version) = root.attribute("version") {
        ensure!(version == "1.0", "unsupported stringsdict plist version");
    }
    let children = element_children(root, "plist")?;
    ensure!(
        children.len() == 1 && children[0].has_tag_name("dict"),
        "expected a single top-level dict in stringsdict"
    );
    let dict = parse_dict(children[0], 1)?;
    for (key, value) in &dict {
        ensure!(
            matches!(value, PlistValue::Dict(_)),
            "stringsdict entry {key:?} must be a dict"
        );
    }
    Ok(dict)
}

fn parse_dict(node: Node<'_, '_>, depth: usize) -> Result<BTreeMap<String, PlistValue>> {
    let children = element_children(node, "dict")?;
    ensure!(
        children.len().is_multiple_of(2),
        "stringsdict dict has unmatched key"
    );
    let mut map = BTreeMap::new();
    let mut iter = children.into_iter();
    while let (Some(key_node), Some(val_node)) = (iter.next(), iter.next()) {
        ensure!(
            key_node.has_tag_name("key"),
            "expected key element in stringsdict dict"
        );
        let key = text_only(key_node, "key")?;
        let value = parse_value(val_node, depth)?;
        insert_unique(&mut map, key, value)?;
    }
    Ok(map)
}

fn parse_value(node: Node<'_, '_>, depth: usize) -> Result<PlistValue> {
    if matches!(node.tag_name().name(), "dict" | "array") {
        ensure!(
            depth < MAX_CONTAINERS,
            "stringsdict exceeds {MAX_CONTAINERS} nested containers"
        );
    }
    match node.tag_name().name() {
        "dict" => parse_dict(node, depth + 1).map(PlistValue::Dict),
        "array" => element_children(node, "array")?
            .into_iter()
            .map(|child| parse_value(child, depth + 1))
            .collect::<Result<Vec<_>>>()
            .map(PlistValue::Array),
        "string" => text_only(node, "string").map(PlistValue::String),
        "integer" => text_only(node, "integer").map(PlistValue::Integer),
        "real" => text_only(node, "real").map(PlistValue::Real),
        "date" => text_only(node, "date").map(PlistValue::Date),
        "data" => text_only(node, "data").map(|text| {
            let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
            PlistValue::Data(compact)
        }),
        "true" => {
            ensure_empty(node, "true")?;
            Ok(PlistValue::Bool(true))
        }
        "false" => {
            ensure_empty(node, "false")?;
            Ok(PlistValue::Bool(false))
        }
        tag => anyhow::bail!("unsupported stringsdict plist element {tag:?}"),
    }
}

fn element_children<'a, 'input>(
    node: Node<'a, 'input>,
    tag: &str,
) -> Result<Vec<Node<'a, 'input>>> {
    let mut children = Vec::new();
    for child in node.children() {
        if child.is_element() {
            children.push(child);
        } else if child.is_text() {
            ensure!(
                child.text().is_none_or(|text| text.trim().is_empty()),
                "unexpected text inside stringsdict {tag:?}"
            );
        }
    }
    Ok(children)
}

fn text_only(node: Node<'_, '_>, tag: &str) -> Result<String> {
    let mut text = String::new();
    for child in node.children() {
        ensure!(
            !child.is_element(),
            "stringsdict {tag:?} must contain text only"
        );
        if child.is_text() {
            if let Some(chunk) = child.text() {
                text.push_str(chunk);
            }
        }
    }
    Ok(text)
}

fn ensure_empty(node: Node<'_, '_>, tag: &str) -> Result<()> {
    let has_content = node.children().any(|child| {
        child.is_element()
            || (child.is_text() && child.text().is_some_and(|t| !t.trim().is_empty()))
    });
    ensure!(!has_content, "stringsdict {tag:?} must be empty");
    Ok(())
}

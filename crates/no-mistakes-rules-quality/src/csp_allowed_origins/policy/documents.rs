//! Parses each format that has a parser. The parser finds where a string starts
//! and ends, and which name belongs to which value.
use no_mistakes_workflow_topology::structured_value::parse_structured_value;
use serde::Deserialize;
use serde_yaml::Value;
use std::path::Path;

mod html;
pub(super) mod template;
mod terraform;

/// `None` for other formats and for text that does not parse.
pub(super) fn parse(path: &Path, text: &str) -> Option<Vec<Value>> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    let text = text.trim_start_matches('\u{feff}');
    // Terraform's own templates are part of its syntax.
    if matches!(extension.as_str(), "tf" | "tfvars" | "hcl") {
        return Some(vec![terraform::parse(text)?]);
    }
    let text = template::fill(text);
    match extension.as_str() {
        "json" | "jsonc" => Some(vec![parse_structured_value(path, &text).ok()?]),
        "yml" | "yaml" => serde_yaml::Deserializer::from_str(&text)
            .map(Value::deserialize)
            .collect::<Result<_, _>>()
            .ok(),
        "toml" => Some(vec![toml::from_str(&text).ok()?]),
        "html" | "htm" | "xhtml" => Some(html::parse(&text)),
        _ => None,
    }
}

pub mod lifecycle;
use no_mistakes_ts_facts::module_facts::arguments::{PathAnchor, PathOrigin};
pub fn owned_origin(origin: &PathOrigin, fixture_dirs: &[String]) -> bool {
    if !origin.alternatives.is_empty() {
        return origin
            .atoms()
            .iter()
            .all(|atom| owned_origin(atom, fixture_dirs));
    }
    if origin.anchor == PathAnchor::Temp {
        return origin.root_tails.is_empty()
            && !origin.segments.iter().any(|segment| segment == "..");
    }
    origin
        .fixed_components(false)
        .any(|segment| fixture_dirs.iter().any(|dir| dir == segment))
}

pub fn json_text_poisons(source: &str) -> bool {
    match jsonc_parser::parse_to_serde_value(source, &jsonc_parser::ParseOptions::default()) {
        Ok(Some(value)) => contains_unstub(&value),
        Ok(None) => false,
        Err(_) => true,
    }
}

fn contains_unstub(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::Object(map) => {
            map.keys()
                .any(|key| matches!(key.as_str(), "unstubEnvs" | "unstubAllEnvs"))
                || map.values().any(contains_unstub)
        }
        serde_json::Value::Array(items) => items.iter().any(contains_unstub),
        _ => false,
    }
}

#[cfg(test)]
mod tests;

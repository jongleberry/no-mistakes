use super::{rust_module_from_path, rust_path, rust_use, Path};
use regex::Regex;
use std::sync::OnceLock;
pub(super) fn rust_mod_names(text: &str, path: &Path, src_root: Option<&Path>) -> Vec<String> {
    let mut mods = extract_named(text, rust_mod_re());
    if let Some(src_root) = src_root {
        for target in rust_path::path_attr_mods(text, path) {
            if let Some(module) = rust_module_from_path(src_root, &target) {
                mods.push(module);
            }
        }
    }
    mods.sort();
    mods.dedup();
    mods
}

pub(super) fn rust_imports(source: &str, module: Option<&str>) -> Vec<String> {
    let mut imports = Vec::new();
    for cap in rust_use_re().captures_iter(source) {
        let kind = cap.get(1).map(|m| m.as_str()).unwrap_or("crate");
        let tree = cap.get(2).map(|m| m.as_str()).unwrap_or("");
        for item in rust_use::expand_rust_use(tree) {
            imports.push(rust_use::qualify_rust_use(
                kind,
                &item.replace("::", "."),
                module,
            ));
        }
    }
    let prefixes: Vec<String> = imports
        .iter()
        .flat_map(|import| rust_use::rust_path_prefixes(import))
        .collect();
    imports.extend(prefixes);
    imports.sort();
    imports.dedup();
    imports
}

fn extract_named(source: &str, re: &Regex) -> Vec<String> {
    let mut values: Vec<String> = re
        .captures_iter(source)
        .filter_map(|cap| cap.get(1).map(|m| m.as_str().replace("::", ".")))
        .collect();
    values.sort();
    values.dedup();
    values
}

fn rust_mod_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?m)^\s*(?:pub(?:\([^)]+\))?\s+)?mod\s+([A-Za-z_]\w*)\s*;").expect("mod")
    })
}

fn rust_use_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?m)^\s*(?:pub(?:\([^)]+\))?\s+)?use\s+(crate|super|self)::(.+?)\s*;")
            .expect("use")
    })
}

use super::super::facts::LangFactMap;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub(super) type Reads = BTreeMap<String, BTreeSet<Vec<String>>>;

// Ruby searches the enclosing modules, nearest first, then the top level.
// A compact "class A::B" adds A::B to that search, without adding A.
pub(super) fn nesting(source: &str, mut node: tree_sitter::Node<'_>) -> Vec<String> {
    let text = &source[node.byte_range()];
    let mut scope = Vec::new();
    if text.contains("::") {
        return Vec::new();
    }
    while let Some(parent) = node.parent() {
        if matches!(parent.kind(), "module" | "class")
            && parent.child_by_field_name("body") == Some(node)
        {
            if let Some(name) = parent.child_by_field_name("name") {
                scope.push(&source[name.byte_range()]);
            }
        }
        node = parent;
    }
    let mut names = Vec::new();
    let mut prefix = String::new();
    for name in scope.into_iter().rev() {
        if name.starts_with("::") {
            prefix.clear();
        }
        prefix.push_str(name.trim_start_matches("::"));
        names.push(prefix.clone());
        prefix.push_str("::");
    }
    names
}

pub(super) fn attach_zeitwerk_refs(facts: &mut LangFactMap, reads: Vec<(PathBuf, Reads)>) {
    // A Rails module key is relative to its innermost configured app. Each
    // directory immediately under app/ contributes an autoload root.
    let mut index: BTreeMap<_, BTreeMap<_, Vec<&PathBuf>>> = BTreeMap::new();
    for file in facts.files.values() {
        if let Some(key) = file.module.as_deref().and_then(app_relative) {
            index
                .entry(&file.package)
                .or_default()
                .entry(key)
                .or_default()
                .push(&file.path);
        }
    }
    for (path, names) in reads {
        let file = &facts.files[&path];
        let Some(app) = index.get(&file.package) else {
            continue;
        };
        for (name, scopes) in names {
            let key = zeitwerk_rel(&name);
            for scope in scopes {
                let Some(targets) = scope
                    .iter()
                    .rev()
                    .map(|prefix| format!("{}/{key}", zeitwerk_rel(prefix)))
                    .chain(std::iter::once(key.clone()))
                    .find_map(|candidate| app.get(candidate.as_str()))
                else {
                    continue;
                };
                facts
                    .declarations
                    .entry(name.clone())
                    .or_default()
                    .extend(targets.iter().copied().cloned());
                if !name.contains("::") {
                    facts
                        .resolved_references
                        .entry(file.path.clone())
                        .or_default()
                        .entry(name.clone())
                        .or_default()
                        .extend(targets.iter().copied().cloned());
                }
            }
        }
    }
}

fn app_relative(module: &str) -> Option<&str> {
    let (_, rest) = module.strip_prefix("app/")?.split_once('/')?;
    Some(rest)
}

fn zeitwerk_rel(name: &str) -> String {
    name.split("::")
        .map(underscore)
        .collect::<Vec<_>>()
        .join("/")
}

fn underscore(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for (index, &ch) in chars.iter().enumerate() {
        if ch.is_uppercase() {
            let prev_lower = index > 0 && chars[index - 1].is_lowercase();
            let next_lower = chars.get(index + 1).is_some_and(|next| next.is_lowercase());
            if index > 0 && (prev_lower || next_lower) {
                out.push('_');
            }
            out.extend(ch.to_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "ruby_zeitwerk_tests.rs"]
mod tests;

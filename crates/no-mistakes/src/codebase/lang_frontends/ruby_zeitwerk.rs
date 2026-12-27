use super::super::facts::LangFactMap;
use std::collections::BTreeMap;
use std::path::PathBuf;

pub(super) fn attach_zeitwerk_refs(facts: &mut LangFactMap) {
    // A Rails module key is relative to its innermost configured app. Each
    // directory immediately under app/ contributes an autoload root.
    let mut index: BTreeMap<_, Vec<&PathBuf>> = BTreeMap::new();
    for file in facts.files.values() {
        if let Some(key) = file.module.as_deref().and_then(app_relative) {
            index
                .entry((&file.package, key))
                .or_default()
                .push(&file.path);
        }
    }
    for file in facts.files.values() {
        for name in &file.references {
            let key = zeitwerk_rel(name);
            let Some(targets) = index.get(&(&file.package, key.as_str())) else {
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

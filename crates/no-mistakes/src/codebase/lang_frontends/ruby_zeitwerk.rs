use super::super::facts::LangFactMap;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct Reads {
    pub(super) names: BTreeMap<String, BTreeSet<Vec<String>>>,
    parents: Vec<(String, Vec<String>)>,
}

impl Reads {
    pub(super) fn record(&mut self, source: &str, node: tree_sitter::Node<'_>) {
        if let Some(name) = super::static_const(source, node) {
            self.names
                .entry(name.to_owned())
                .or_default()
                .insert(nesting(source, node));
        }
        if node.kind() == "class" {
            if let Some(parent) = superclass(source, node) {
                self.parents.push(parent);
            }
        }
    }
}

// Collect literal inheritance during the same parse so a reopened class can
// use its superclass even when the header lives in another file.
fn superclass(source: &str, node: tree_sitter::Node<'_>) -> Option<(String, Vec<String>)> {
    let raw = &source[node.child_by_field_name("name")?.byte_range()];
    let parent = node.child_by_field_name("superclass")?.named_child(0)?;
    let name = &source[parent.byte_range()];
    let valid = |s: &str| super::ruby_const_re().is_match(s.trim_start_matches("::"));
    if !valid(raw) || !valid(name) {
        return None;
    }
    let scope = nesting(source, node);
    let class = candidates(&scope, raw).next()?;
    Some((class, candidates(&scope, name).collect()))
}

fn candidates<'a>(scope: &'a [String], name: &'a str) -> impl Iterator<Item = String> + 'a {
    let key = name.trim_start_matches("::");
    scope
        .iter()
        .rev()
        .filter(move |_| !name.starts_with("::"))
        .map(move |prefix| format!("{prefix}::{key}"))
        .chain(std::iter::once(key.to_owned()))
}

fn inherited<'a>(
    scope: &'a [String],
    parents: &'a BTreeMap<String, String>,
) -> impl Iterator<Item = &'a String> {
    let mut seen = BTreeSet::new();
    let first = scope.last().and_then(|class| parents.get(class));
    std::iter::successors(first, |class| parents.get(*class))
        .take_while(move |class| seen.insert(*class))
}

// Ruby searches the enclosing modules, nearest first, then the top level.
// A compact "class A::B" adds A::B to that search, without adding A.
fn nesting(source: &str, mut node: tree_sitter::Node<'_>) -> Vec<String> {
    let text = &source[node.byte_range()];
    let mut scope = Vec::new();
    if text.starts_with("::") {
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
    let mut inheritance = BTreeMap::new();
    for (path, info) in &reads {
        let package = &facts.files[path].package;
        let Some(app) = index.get(package) else {
            continue;
        };
        let parents = inheritance.entry(package).or_insert_with(BTreeMap::new);
        for (class, alternatives) in &info.parents {
            if let Some(base) = alternatives
                .iter()
                .find(|name| app.contains_key(zeitwerk_rel(name).as_str()))
                .or_else(|| alternatives.last())
            {
                parents.insert(class.clone(), base.clone());
            }
        }
    }
    for (path, info) in reads {
        let file = &facts.files[&path];
        let Some(app) = index.get(&file.package) else {
            continue;
        };
        let parents = &inheritance[&file.package];
        for (name, scopes) in info.names {
            let key = zeitwerk_rel(&name);
            for scope in scopes {
                let Some(targets) = scope
                    .iter()
                    .rev()
                    .chain(inherited(&scope, parents))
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
    Some(rest.strip_prefix("concerns/").unwrap_or(rest))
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

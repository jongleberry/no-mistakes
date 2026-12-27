use super::super::facts::LangFactMap;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

#[path = "ruby_constant_reads.rs"]
mod constants;
pub(super) use constants::Reads;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Ancestor {
    Superclass,
    Included,
    Prepended,
}

fn inherited<'a>(
    scope: &'a [String],
    parents: &'a BTreeMap<String, Vec<(Ancestor, String)>>,
) -> impl Iterator<Item = &'a String> {
    let mut seen = BTreeSet::new();
    let mut stack: Vec<_> = scope
        .last()
        .and_then(|class| parents.get(class))
        .into_iter()
        .flatten()
        .collect();
    std::iter::from_fn(move || {
        while let Some((_, base)) = stack.pop() {
            if seen.insert(base) {
                stack.extend(parents.get(base).into_iter().flatten());
                return Some(base);
            }
        }
        None
    })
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
        for (class, alternatives, kind) in &info.parents {
            if let Some(base) = alternatives
                .iter()
                .find(|name| app.contains_key(zeitwerk_rel(name).as_str()))
                .or_else(|| alternatives.last())
            {
                let ancestors = parents.entry(class.clone()).or_insert_with(Vec::new);
                ancestors.push((*kind, base.clone()));
            }
        }
    }
    // Pop prepends before includes and includes before the superclass.
    // A stable sort leaves the latest call first within each group.
    for ancestors in inheritance
        .values_mut()
        .flat_map(|classes| classes.values_mut())
    {
        ancestors.sort_by_key(|(kind, _)| *kind);
    }
    for (path, info) in reads {
        let file = &facts.files[&path];
        let Some(app) = index.get(&file.package) else {
            continue;
        };
        let parents = &inheritance[&file.package];
        for (name, scopes) in info.names {
            let key = zeitwerk_rel(&name);
            for (scope, receiver) in scopes {
                let Some(targets) = scope
                    .iter()
                    .rev()
                    .chain(inherited(&scope, parents))
                    .map(|prefix| format!("{}/{key}", zeitwerk_rel(prefix)))
                    .chain((!receiver).then(|| key.clone()))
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

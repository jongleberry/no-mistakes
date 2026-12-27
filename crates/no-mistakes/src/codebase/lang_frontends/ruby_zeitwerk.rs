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

type App<'a> = BTreeMap<&'a str, Vec<&'a PathBuf>>;

fn namespace_exists(app: &App<'_>, name: &str) -> bool {
    let key = zeitwerk_rel(name);
    let prefix = format!("{key}/");
    app.contains_key(key.as_str())
        || app
            .range(prefix.as_str()..)
            .next()
            .is_some_and(|(path, _)| path.starts_with(&prefix))
}

// A qualified name resolves its first component in enclosing scopes before
// Ruby falls back to the top level. Only the final namespace enters nesting.
fn qualified(app: &App<'_>, outer: &[String], name: &str) -> String {
    if let Some(absolute) = name.strip_prefix("::") {
        return absolute.to_owned();
    }
    let first = name.split("::").next().unwrap_or(name);
    outer
        .iter()
        .rev()
        .find(|prefix| namespace_exists(app, &format!("{prefix}::{first}")))
        .map_or_else(|| name.to_owned(), |prefix| format!("{prefix}::{name}"))
}

fn resolve_nesting(app: &App<'_>, raw: &[String]) -> Vec<String> {
    let mut names = Vec::<String>::new();
    for name in raw {
        let resolved = if name.contains("::") {
            qualified(app, &names, name)
        } else if let Some(parent) = names.last() {
            format!("{parent}::{name}")
        } else {
            name.clone()
        };
        names.push(resolved);
    }
    names
}

fn inherited<'a>(
    scope: &'a [String],
    parents: &'a BTreeMap<String, Vec<(Ancestor, String)>>,
) -> impl Iterator<Item = &'a String> {
    // Apply inclusions in source order, leaving a shared ancestor at the
    // position of its first inclusion. Search the resulting order backwards.
    let mut seen = BTreeSet::new();
    let mut order = Vec::new();
    let mut stack: Vec<_> = scope.last().map(|name| (name, false)).into_iter().collect();
    while let Some((base, emit)) = stack.pop() {
        if emit {
            order.push(base);
        } else if seen.insert(base) {
            if Some(base) != scope.last() {
                stack.push((base, true));
            }
            if let Some(bases) = parents.get(base) {
                stack.extend(bases.iter().rev().map(|(_, name)| (name, false)));
            }
        }
    }
    order.into_iter().rev()
}

pub(super) fn attach_zeitwerk_refs(facts: &mut LangFactMap, reads: Vec<(PathBuf, Reads)>) {
    // A Rails module key is relative to its innermost configured app. Each
    // directory immediately under app/ contributes an autoload root.
    let mut index: BTreeMap<_, App<'_>> = BTreeMap::new();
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
        for (raw, base, kind) in &info.parents {
            let mut scope = resolve_nesting(app, raw);
            let Some(owner) = scope.last().cloned() else {
                continue;
            };
            if *kind == Ancestor::Superclass {
                scope.pop();
            }
            let name = qualified(app, &scope, base);
            parents
                .entry(owner)
                .or_insert_with(Vec::new)
                .push((*kind, name));
        }
    }
    // Order the superclass, includes and prepends in that order. The stable
    // sort keeps recorded order within each kind. Inherited lookup reverses it.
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
            for (raw, receiver) in scopes {
                let mut scope = resolve_nesting(app, &raw);
                if receiver {
                    scope = scope.pop().into_iter().collect();
                }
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

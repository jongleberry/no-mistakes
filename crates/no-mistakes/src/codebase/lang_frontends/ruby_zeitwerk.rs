use super::super::facts::LangFactMap;
use std::collections::BTreeMap;
use std::path::PathBuf;

#[path = "ruby_zeitwerk_ancestors.rs"]
mod ancestors;
use ancestors::{inherited, Hierarchy};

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

fn namespace_exists(app: &App<'_>, key: &str) -> bool {
    let prefix = format!("{key}/");
    app.contains_key(key)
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
        .find(|prefix| namespace_exists(app, &zeitwerk_rel(&format!("{prefix}::{first}"))))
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
    let mut inheritance: BTreeMap<_, Hierarchy> = BTreeMap::new();
    for (path, info) in &reads {
        let file = &facts.files[path];
        let package = &file.package;
        let Some(app) = index.get(package) else {
            continue;
        };
        let parents = inheritance.entry(package).or_default();
        for (raw, base, kind) in &info.parents {
            let mut scope = resolve_nesting(app, raw);
            let Some(owner) = scope.last().cloned() else {
                continue;
            };
            if *kind == Ancestor::Superclass {
                scope.pop();
            }
            let name = qualified(app, &scope, base);
            parents.record(file.module.as_deref(), owner, *kind, name);
        }
    }
    for hierarchy in inheritance.values_mut() {
        hierarchy.sort();
    }
    for (path, info) in reads {
        let file = &facts.files[&path];
        let Some(app) = index.get(&file.package) else {
            continue;
        };
        let parents = inheritance[&file.package].for_reader(file.module.as_deref());
        for (name, scopes) in info.names {
            let key = zeitwerk_rel(&name);
            let first = key.split('/').next().unwrap_or_default();
            let suffix = &key[first.len()..];
            for (raw, receiver) in scopes {
                let mut scope = resolve_nesting(app, &raw);
                if receiver {
                    scope = scope.pop().into_iter().collect();
                }
                // Ruby resolves the first segment before looking up the rest.
                // An implicit directory namespace shadows outer files too.
                let Some(targets) = scope
                    .iter()
                    .rev()
                    .chain(inherited(&scope, parents))
                    .map(|prefix| format!("{}/{first}", zeitwerk_rel(prefix)))
                    .chain((!receiver).then(|| first.to_owned()))
                    .find(|candidate| namespace_exists(app, candidate))
                    .and_then(|mut candidate| {
                        candidate.push_str(suffix);
                        app.get(candidate.as_str())
                    })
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

use super::super::facts::LangFactMap;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::PathBuf;

#[path = "ruby_zeitwerk_ancestors.rs"]
mod ancestors;
#[path = "ruby_inherited_workers.rs"]
mod workers;
use ancestors::Hierarchy;

#[path = "ruby_constant_reads.rs"]
mod constants;
pub(super) use constants::Reads;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Ancestor {
    Superclass,
    Included,
    Prepended,
}

type App<'a> = BTreeMap<Cow<'a, str>, Vec<&'a PathBuf>>;

fn namespace_exists(app: &App<'_>, key: &str) -> bool {
    let prefix = format!("{key}/");
    app.contains_key(key)
        || app
            .range(Cow::Borrowed(prefix.as_str())..)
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
    let mut index: BTreeMap<_, App<'_>> = BTreeMap::new();
    for file in facts.files.values() {
        if let Some(key) = file.module.as_deref().and_then(app_relative) {
            index
                .entry(&file.package)
                .or_default()
                .entry(autoload_key(key))
                .or_default()
                .push(&file.path);
        }
    }
    let inherited = workers::inherited(facts, &reads, &index);
    let mut inputs = BTreeMap::<_, Vec<_>>::new();
    for (path, info) in &reads {
        let file = &facts.files[path];
        if !info.parents.is_empty() {
            inputs
                .entry(&file.package)
                .or_default()
                .push((file.module.as_deref(), info));
        }
    }
    let inheritance: BTreeMap<_, _> = index
        .iter()
        .map(|(&package, app)| {
            let files = inputs.remove(package).unwrap_or_default();
            (package, hierarchy(app, &files))
        })
        .collect();
    for (path, info) in reads {
        let file = &facts.files[&path];
        let Some(app) = index.get(&file.package) else {
            continue;
        };
        let parents = &inheritance[&file.package];
        for (name, scopes) in info.names {
            for (raw, receiver) in scopes {
                let mut scope = resolve_nesting(app, &raw);
                if receiver {
                    scope = scope.pop().into_iter().collect();
                }
                for (candidate, _) in
                    parents.lookup(app, &scope, &name, file.module.as_deref(), receiver, false)
                {
                    let Some(targets) = app.get(zeitwerk_rel(&candidate).as_str()) else {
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
    for (path, name) in inherited {
        let file = facts
            .files
            .get_mut(&path)
            .expect("worker came from the same fact map");
        file.queue_workers.push(name);
        file.queue_workers.sort();
        file.queue_workers.dedup();
    }
}

// Resolve against a complete round so the path order of a wrapper or
// superclass cannot decide which names it supplies. Mixin candidates are
// optional during lookup, so each round can only add alternatives from the
// finite app index. Rebuild in source order to preserve include precedence.
fn hierarchy(app: &App<'_>, files: &[(Option<&str>, &Reads)]) -> Hierarchy {
    let mut providers = None;
    loop {
        let mut next = Hierarchy::default();
        for &(module, info) in files {
            next.record(app, module, info, providers.as_ref());
        }
        next.sort();
        if providers
            .as_ref()
            .is_some_and(|prev| prev.edge_count() == next.edge_count())
        {
            return next;
        }
        providers = Some(next);
    }
}

fn app_relative(module: &str) -> Option<&str> {
    let (_, rest) = module.strip_prefix("app/")?.split_once('/')?;
    Some(rest.strip_prefix("concerns/").unwrap_or(rest))
}

// Zeitwerk maps café_service.rb to CaféService; ActiveSupport underscore is ASCII-only.
pub(super) fn zeitwerk_rel(name: &str) -> String {
    constant_path(name, char::is_uppercase, char::is_lowercase)
}

pub(super) fn autoload_rel(name: &str) -> String {
    constant_path(name, |c| c.is_ascii_uppercase(), |c| c.is_ascii_lowercase())
}

// Rails camelizes both report_2025.rb and report2025.rb to Report2025.
// Only normalize Zeitwerk paths. ActiveSupport autoload uses underscore directly.
fn autoload_key(path: &str) -> Cow<'_, str> {
    static NUMBER: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    NUMBER
        .get_or_init(|| regex::Regex::new(r"_([0-9])").expect("numeric word"))
        .replace_all(path, "$1")
}

fn constant_path(name: &str, upper: fn(char) -> bool, lower: fn(char) -> bool) -> String {
    let path = name.replace("::", "/");
    let mut chars = path.chars().peekable();
    let (mut prev, mut out) = ('/', String::with_capacity(path.len()));
    while let Some(ch) = chars.next() {
        let acronym_end = upper(prev) && chars.peek().is_some_and(|&next| lower(next));
        if upper(ch) && (lower(prev) || prev.is_ascii_digit() || acronym_end) {
            out.push('_');
        }
        out.extend(ch.to_lowercase());
        prev = ch;
    }
    out
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "ruby_zeitwerk_tests.rs"]
mod tests;

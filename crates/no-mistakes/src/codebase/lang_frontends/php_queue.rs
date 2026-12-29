use super::{extract_named, extract_php_uses, php_namespace_re};
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::OnceLock;

pub(super) fn extract_php_requires(source: &str) -> Vec<String> {
    extract_named(source, php_require_re())
        .into_iter()
        .filter_map(|raw| {
            Path::new(&raw)
                .file_stem()
                .map(|name| no_mistakes_invocation::RepoPath::slash_os_display(Path::new(name)))
        })
        .collect()
}

fn php_require_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"(?:require|include)(?:_once)?\s*(?:\(?\s*(?:__DIR__\s*\.\s*)?)['"]([^'"]+)['"]"#,
        )
        .expect("php require")
    })
}

pub(super) fn extract_laravel_dispatches(source: &str) -> Vec<String> {
    let uses = extract_php_uses(source);
    // The shared import list contains both the target and its alias.
    let aliased: BTreeSet<_> = uses
        .iter()
        .filter_map(|import| import.split_once('=').map(|(_, target)| target))
        .collect();
    let mut bindings = BTreeMap::new();
    for import in uses
        .iter()
        .filter(|value| !aliased.contains(value.as_str()))
    {
        let (alias, target) = import
            .split_once('=')
            .unwrap_or_else(|| (import.rsplit('.').next().unwrap_or_default(), import));
        bindings.insert(alias.to_ascii_lowercase(), target.trim_start_matches('.'));
    }
    let namespace = php_namespace_re()
        .captures(source)
        .and_then(|cap| cap.get(1))
        .map(|m| m.as_str().replace('\\', "."));
    let mut names = Vec::new();
    for call in laravel_dispatch_re().captures_iter(source) {
        let raw = call[1].replace('\\', ".");
        names.push(resolve_php_queue_name(
            &raw,
            &bindings,
            namespace.as_deref(),
        ));
    }
    names.sort();
    names.dedup();
    names
}

fn resolve_php_queue_name(
    name: &str,
    bindings: &BTreeMap<String, &str>,
    namespace: Option<&str>,
) -> String {
    // PHP resolves a class once. Emitting its short name too would invent a
    // second job, potentially connecting an unrelated global worker.
    if let Some(absolute) = name.strip_prefix('.') {
        return absolute.to_owned();
    }
    let first = name.split_once('.').map_or(name, |(first, _)| first);
    if let Some(target) = bindings.get(&first.to_ascii_lowercase()) {
        return format!("{target}{}", &name[first.len()..]);
    }
    namespace.map_or_else(|| name.to_owned(), |ns| format!("{ns}.{name}"))
}

pub(super) fn laravel_queue_identities(classes: &[String]) -> Vec<String> {
    let qualified: Vec<String> = classes
        .iter()
        .filter(|name| name.contains('.'))
        .cloned()
        .collect();
    if qualified.is_empty() {
        classes.to_vec()
    } else {
        qualified
    }
}

fn laravel_dispatch_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?:^|[^\w\\])([A-Za-z_\\][A-Za-z0-9_\\]*)::dispatch\s*\(").expect("dispatch")
    })
}

pub(super) fn php_should_queue_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\bimplements\s+[^{;]*\bShouldQueue\b").expect("shouldqueue"))
}

pub(super) fn extract_messenger_dispatches(source: &str) -> Vec<String> {
    extract_named(source, messenger_dispatch_re())
}

pub(super) fn extract_messenger_workers(source: &str) -> Vec<String> {
    let mut names = extract_named(source, messenger_as_handler_re());
    names.extend(extract_named(source, messenger_interface_re()));
    names.extend(extract_named(source, messenger_invoke_re()));
    names.sort();
    names.dedup();
    names
}

fn messenger_dispatch_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\bdispatch\(\s*new\s+([A-Za-z_\\][A-Za-z0-9_\\]*)")
            .expect("messenger dispatch")
    })
}

fn messenger_as_handler_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"#\[AsMessageHandler[^\]]*\]\s*(?:final\s+)?class\s+([A-Za-z_][A-Za-z0-9_]*)")
            .expect("as handler")
    })
}

fn messenger_interface_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"class\s+([A-Za-z_][A-Za-z0-9_]*)\s+implements\s+[^{]*\bMessageHandlerInterface\b",
        )
        .expect("handler interface")
    })
}

fn messenger_invoke_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"function\s+__invoke\s*\(\s*([A-Za-z_\\][A-Za-z0-9_\\]*)").expect("invoke")
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "php_queue_tests.rs"]
mod tests;

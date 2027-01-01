use super::extract_named;
use regex::Regex;
use std::collections::BTreeMap;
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

pub(super) fn laravel_jobs(names: Option<&super::super::facts::SubjectSymbols>) -> Vec<String> {
    names
        .into_iter()
        .flat_map(|names| &names.laravel_dispatches)
        .cloned()
        .collect()
}

pub(super) fn link_laravel(facts: &mut super::LangFactMap) {
    // Only a declared Events trait use proves that a dispatch is not a job.
    // Keep unresolved dispatches visible to the unmatched-producer check.
    let mut events = BTreeMap::new();
    for file in facts.files.values_mut() {
        if let Some(names) = &mut file.php_names {
            file.queue_workers = std::mem::take(&mut names.laravel_workers);
            if !names.laravel_events.is_empty() {
                events
                    .entry(file.package.clone())
                    .or_insert_with(std::collections::BTreeSet::new)
                    .append(&mut names.laravel_events);
            }
        }
    }
    for file in facts.files.values_mut() {
        if let Some(local) = events.get(&file.package) {
            file.queue_enqueues
                .retain(|job| !local.contains(&job.to_ascii_lowercase()));
        }
    }
}

pub(super) fn messenger_jobs(names: Option<&super::super::facts::SubjectSymbols>) -> Vec<String> {
    names
        .into_iter()
        .flat_map(|names| &names.php_dispatches)
        .cloned()
        .collect()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "php_queue_tests.rs"]
mod tests;

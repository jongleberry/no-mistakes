use super::entries;
use super::select;
use crate::codebase::structured_value::YamlDocuments;
use crate::codebase::ts_source::SourceStore;
use serde_yaml::Value;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;
use std::sync::Arc;

pub(super) struct ParsedConfig {
    pub(super) relative: String,
    pub(super) project: String,
    pub(super) source: Arc<str>,
    pub(super) documents: Arc<YamlDocuments>,
}

pub(super) struct LoadResult {
    pub(super) parsed: Vec<ParsedConfig>,
    pub(super) findings: Vec<super::RuleFinding>,
    pub(super) broken_projects: BTreeSet<String>,
}

pub(super) fn load(
    root: &Path,
    files: &[String],
    tracked: &[String],
    tracked_set: &BTreeSet<&str>,
    sources: &SourceStore,
) -> LoadResult {
    let mut findings = Vec::new();
    let mut broken_projects = BTreeSet::new();
    let (seeds, missing) = select::seeds(files, tracked_set);
    for relative in missing {
        broken_projects.insert(config_directory(&relative));
        findings.push(super::finding(
            &relative,
            1,
            format!(
                "configured config `{relative}` is not tracked. Point files at a tracked ast-grep config, rule directory, or rule YAML file."
            ),
            Some(relative.clone()),
        ));
    }
    let mut seen = BTreeMap::new();
    let mut queue = VecDeque::new();
    let mut parsed = Vec::new();
    for relative in seeds {
        remember(&mut seen, &mut queue, &mut parsed, relative, None);
    }
    while let Some(relative) = queue.pop_front() {
        let inherited = seen
            .get(&relative)
            .and_then(|visit| visit.project.clone());
        let (source, documents) = match sources.parse_structured_yaml_path(
            &crate::config::resolve(root, Path::new(&relative)),
        ) {
            Ok(parsed) => parsed,
            Err(error) => {
                let broken = inherited.unwrap_or_else(|| config_directory(&relative));
                broken_projects.insert(broken);
                findings.push(super::finding(
                    &relative,
                    1,
                    format!("failed to read `{relative}` ({error})."),
                    None,
                ));
                continue;
            }
        };
        for (line, message) in &documents.errors {
            let broken = inherited
                .clone()
                .unwrap_or_else(|| config_directory(&relative));
            broken_projects.insert(broken);
            findings.push(super::finding(&relative, *line, message.clone(), None));
        }
        if documents.values.is_empty() {
            continue;
        }
        let project = project_for(&relative, &documents.values, inherited.as_deref().unwrap_or(""));
        if !documents.errors.is_empty() {
            broken_projects.insert(project.clone());
        }
        let index = parsed.len();
        let visit = seen
            .get_mut(&relative)
            .expect("queued config was remembered");
        visit.parsed = Some(index);
        if visit.project.is_none() || (visit.project.as_deref() == Some("") && !project.is_empty())
        {
            visit.project = Some(project.clone());
        }
        for value in &documents.values {
            enqueue_rule_dirs(
                &relative,
                value,
                tracked,
                &project,
                &mut seen,
                &mut queue,
                &mut parsed,
            );
        }
        parsed.push(ParsedConfig {
            relative,
            project,
            source,
            documents,
        });
    }
    LoadResult {
        parsed,
        findings,
        broken_projects,
    }
}

fn project_for(relative: &str, documents: &[Value], inherited: &str) -> String {
    let owns_project = documents
        .iter()
        .any(|value| !entries::rule_directories(value).is_empty());
    if owns_project {
        config_directory(relative)
    } else {
        inherited.to_string()
    }
}

fn config_directory(relative: &str) -> String {
    match Path::new(relative).parent() {
        Some(parent) if !parent.as_os_str().is_empty() => {
            no_mistakes_invocation::RepoPath::slash_portable_display(parent)
        }
        _ => String::new(),
    }
}

struct Visit {
    project: Option<String>,
    parsed: Option<usize>,
}

fn enqueue_rule_dirs(
    relative: &str,
    value: &Value,
    tracked: &[String],
    project: &str,
    seen: &mut BTreeMap<String, Visit>,
    queue: &mut VecDeque<String>,
    parsed: &mut [ParsedConfig],
) {
    for dir in entries::rule_directories(value) {
        let Some(prefix) = select::child_prefix(relative, &dir) else {
            continue;
        };
        for candidate in tracked {
            if candidate.starts_with(&prefix) && select::is_yaml(candidate) {
                remember(
                    seen,
                    queue,
                    parsed,
                    candidate.clone(),
                    Some(project.to_string()),
                );
            }
        }
    }
}

fn remember(
    seen: &mut BTreeMap<String, Visit>,
    queue: &mut VecDeque<String>,
    parsed: &mut [ParsedConfig],
    relative: String,
    project: Option<String>,
) {
    if let Some(visit) = seen.get_mut(&relative) {
        if let Some(new_project) = project {
            if visit
                .project
                .as_deref()
                .is_none_or(|old| old.is_empty() && !new_project.is_empty())
            {
                visit.project = Some(new_project.clone());
                if let Some(index) = visit.parsed {
                    parsed[index].project = new_project;
                }
            }
        }
        return;
    }
    seen.insert(relative.clone(), Visit { project, parsed: None });
    queue.push_back(relative);
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "scan_tests.rs"]
mod tests;

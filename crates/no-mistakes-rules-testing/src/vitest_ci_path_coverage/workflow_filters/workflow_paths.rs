use super::super::globs::{compile_patterns, CompiledGlob};
use serde_yaml::Value;

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(super) struct UnreadablePathGlob {
    pub(super) option: String,
    pub(super) error: String,
}

#[derive(Clone, Debug)]
pub(super) enum WorkflowPathFilters {
    Unrestricted,
    Restricted {
        predicates: Vec<WorkflowPathPredicate>,
        invalid_globs: Vec<UnreadablePathGlob>,
    },
    NotFileTriggered,
}

/// The `paths` or `paths-ignore` list of one file event.
#[derive(Clone, Debug)]
pub(super) struct WorkflowPathPredicate {
    /// The option to edit, such as `on.pull_request.paths`.
    pub(super) option: String,
    patterns: EventPatterns,
}

#[derive(Clone, Debug)]
enum EventPatterns {
    Paths(Vec<CompiledGlob>),
    PathsIgnore(Vec<CompiledGlob>),
}

impl WorkflowPathPredicate {
    fn new(event: &str, patterns: EventPatterns) -> Self {
        let key = match patterns {
            EventPatterns::Paths(_) => "paths",
            EventPatterns::PathsIgnore(_) => "paths-ignore",
        };
        Self {
            option: format!("on.{event}.{key}"),
            patterns,
        }
    }

    pub(super) fn allows(&self, path: &str) -> bool {
        match &self.patterns {
            EventPatterns::Paths(patterns) => super::selected_by(patterns, path),
            EventPatterns::PathsIgnore(patterns) => !super::selected_by(patterns, path),
        }
    }
}

pub(super) fn workflow_path_filters(value: &Value) -> WorkflowPathFilters {
    let mut predicates = Vec::new();
    let mut invalid_globs = Vec::new();
    let mut has_file_event = false;
    let Some(on) = value.get("on") else {
        return WorkflowPathFilters::NotFileTriggered;
    };
    for (name, event) in workflow_events(on) {
        let Some(kind) = FileEventKind::from_name(name) else {
            continue;
        };
        let Some(event) = file_event(kind, event) else {
            continue;
        };
        has_file_event = true;
        match event {
            EventPaths::Unrestricted => return WorkflowPathFilters::Unrestricted,
            EventPaths::Limited(patterns) => {
                predicates.push(WorkflowPathPredicate::new(name, patterns));
            }
            EventPaths::InvalidGlob { key, error } => {
                invalid_globs.push(UnreadablePathGlob {
                    option: format!("on.{name}.{key}"),
                    error,
                });
            }
        }
    }
    if has_file_event {
        WorkflowPathFilters::Restricted {
            predicates,
            invalid_globs,
        }
    } else {
        WorkflowPathFilters::NotFileTriggered
    }
}

#[derive(Clone, Copy)]
enum FileEventKind {
    PullRequest,
    Push,
}

impl FileEventKind {
    fn from_name(name: &str) -> Option<Self> {
        match name {
            "pull_request" | "pull_request_target" => Some(Self::PullRequest),
            "push" => Some(Self::Push),
            _ => None,
        }
    }
}

enum EventPaths {
    Unrestricted,
    Limited(EventPatterns),
    InvalidGlob { key: &'static str, error: String },
}

/// How a workflow can start, apart from its path limits.
pub(super) struct WorkflowStarts {
    /// Other workflows can call it.
    pub(super) by_call: bool,
    /// Something else than a call can start it, or its `on` cannot be read.
    pub(super) by_event: bool,
}

pub(super) fn workflow_starts(value: &Value) -> WorkflowStarts {
    let events = value.get("on").map(workflow_events).unwrap_or_default();
    let calls = events
        .iter()
        .filter(|(name, _)| *name == "workflow_call")
        .count();
    WorkflowStarts {
        by_call: calls > 0,
        by_event: calls == 0 || events.len() > calls,
    }
}

fn workflow_events(on: &Value) -> Vec<(&str, Option<&Value>)> {
    match on {
        Value::Mapping(events) => events
            .iter()
            .filter_map(|(name, event)| name.as_str().map(|name| (name, Some(event))))
            .collect(),
        Value::Sequence(events) => events
            .iter()
            .filter_map(|event| event.as_str().map(|name| (name, None)))
            .collect(),
        Value::String(name) => vec![(name.as_str(), None)],
        _ => Vec::new(),
    }
}

fn file_event(kind: FileEventKind, event: Option<&Value>) -> Option<EventPaths> {
    let Some(map) = event.and_then(Value::as_mapping) else {
        return Some(EventPaths::Unrestricted);
    };
    if matches!(kind, FileEventKind::Push) && push_is_tag_only(map) {
        return None;
    }
    for key in ["paths", "paths-ignore"] {
        if let Some(paths) = event_path_patterns(map, key) {
            return Some(match paths {
                Ok(paths) if key == "paths" => EventPaths::Limited(EventPatterns::Paths(paths)),
                Ok(paths) => EventPaths::Limited(EventPatterns::PathsIgnore(paths)),
                Err(error) => EventPaths::InvalidGlob { key, error },
            });
        }
    }
    Some(EventPaths::Unrestricted)
}

fn push_is_tag_only(map: &serde_yaml::Mapping) -> bool {
    (map_contains_key(map, "tags") || map_contains_key(map, "tags-ignore"))
        && !map_contains_key(map, "branches")
        && !map_contains_key(map, "branches-ignore")
}

fn event_path_patterns(
    map: &serde_yaml::Mapping,
    key: &str,
) -> Option<Result<Vec<CompiledGlob>, String>> {
    let patterns = map
        .get(Value::String(key.to_string()))
        .and_then(Value::as_sequence)?
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect::<Vec<_>>();
    if patterns.is_empty() {
        None
    } else {
        Some(compile_patterns(&patterns).map_err(|error| error.to_string()))
    }
}

fn map_contains_key(map: &serde_yaml::Mapping, key: &str) -> bool {
    map.contains_key(Value::String(key.to_string()))
}

#[cfg(test)]
mod tests;

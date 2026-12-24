use super::super::globs::{compile_patterns, CompiledGlob};
use serde_yaml::Value;

const WORKFLOW_CALL: &str = "workflow_call";

#[derive(Clone, Debug)]
pub(super) enum WorkflowPathFilters {
    Unrestricted,
    Restricted(Vec<WorkflowPathPredicate>),
    NotFileTriggered,
    /// A reusable workflow that no workflow with a trigger of its own reaches.
    NotCalled,
}

#[derive(Clone, Debug)]
pub(super) struct WorkflowPathPredicate {
    /// The key to change, such as `.github/workflows/ci.yml on.push.paths`.
    pub(super) key: String,
    ignore: bool,
    patterns: Vec<CompiledGlob>,
}

impl WorkflowPathFilters {
    pub(super) fn allows(&self, path: &str) -> bool {
        match self {
            WorkflowPathFilters::Unrestricted => true,
            WorkflowPathFilters::Restricted(predicates) => {
                predicates.iter().any(|predicate| predicate.allows(path))
            }
            WorkflowPathFilters::NotFileTriggered | WorkflowPathFilters::NotCalled => false,
        }
    }

    /// The triggers of a reusable workflow and of its callers, any of which
    /// can start it.
    pub(super) fn join(self, other: Self) -> Self {
        use WorkflowPathFilters::{NotCalled, NotFileTriggered, Restricted, Unrestricted};
        match (self, other) {
            (Unrestricted, _) | (_, Unrestricted) => Unrestricted,
            (Restricted(mut left), Restricted(right)) => {
                left.extend(right);
                Restricted(left)
            }
            (Restricted(paths), _) | (_, Restricted(paths)) => Restricted(paths),
            (NotFileTriggered, _) | (_, NotFileTriggered) => NotFileTriggered,
            (NotCalled, NotCalled) => NotCalled,
        }
    }
}

impl WorkflowPathPredicate {
    fn allows(&self, path: &str) -> bool {
        super::selected_by(&self.patterns, path) != self.ignore
    }
}

/// The file triggers that the workflow at `rel` declares itself.
pub(super) fn workflow_path_filters(rel: &str, value: &Value) -> WorkflowPathFilters {
    let mut predicates = Vec::new();
    let events = value.get("on").map(workflow_events).unwrap_or_default();
    for (name, event) in &events {
        let Some(paths) = FileEventKind::from_name(name).and_then(|kind| file_event(kind, *event))
        else {
            continue;
        };
        let EventPaths::Limited {
            option,
            ignore,
            patterns,
        } = paths
        else {
            return WorkflowPathFilters::Unrestricted;
        };
        predicates.push(WorkflowPathPredicate {
            key: format!("{rel} on.{name}.{option}"),
            ignore,
            patterns,
        });
    }
    if !predicates.is_empty() {
        WorkflowPathFilters::Restricted(predicates)
    } else if !events.is_empty() && events.iter().all(|(name, _)| *name == WORKFLOW_CALL) {
        WorkflowPathFilters::NotCalled
    } else {
        WorkflowPathFilters::NotFileTriggered
    }
}

pub(super) fn is_reusable(value: &Value) -> bool {
    value
        .get("on")
        .map(workflow_events)
        .unwrap_or_default()
        .iter()
        .any(|(name, _)| *name == WORKFLOW_CALL)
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
    Limited {
        option: &'static str,
        ignore: bool,
        patterns: Vec<CompiledGlob>,
    },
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
    for (option, ignore) in [("paths", false), ("paths-ignore", true)] {
        if let Some(patterns) = event_path_patterns(map, option) {
            return Some(EventPaths::Limited {
                option,
                ignore,
                patterns,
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

fn event_path_patterns(map: &serde_yaml::Mapping, key: &str) -> Option<Vec<CompiledGlob>> {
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
        compile_patterns(&patterns).ok()
    }
}

fn map_contains_key(map: &serde_yaml::Mapping, key: &str) -> bool {
    map.contains_key(Value::String(key.to_string()))
}

#[cfg(test)]
mod tests;

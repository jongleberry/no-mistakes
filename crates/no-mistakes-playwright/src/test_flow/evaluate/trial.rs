use super::Runtime;
use crate::test_flow::Trial;

pub(super) fn resolve_trial(
    bindings: &no_mistakes_ts_facts::fx::FxHashMap<oxc_semantic::SymbolId, Runtime<'_>>,
    trial: Trial,
) -> Option<bool> {
    match trial {
        Trial::Absent => Some(false),
        Trial::Literal(value) => Some(value),
        Trial::Binding(id) => match bindings.get(&id) {
            Some(Runtime::Boolean(value)) => Some(*value),
            Some(Runtime::Absent) => Some(false),
            _ => None,
        },
        Trial::Unknown => None,
    }
}

pub(super) fn trial_action(
    receiver: &Runtime<'_>,
    method: &str,
    args: &[Runtime<'_>],
) -> Option<bool> {
    let options = match (receiver, method) {
        (Runtime::Page(_), "dragAndDrop" | "setChecked") => 2,
        (Runtime::Locator(_), "dragTo" | "setChecked") => 1,
        (Runtime::Page(_), "check" | "click" | "dblclick" | "hover" | "tap" | "uncheck") => 1,
        (Runtime::Locator(_), "check" | "click" | "dblclick" | "hover" | "tap" | "uncheck") => 0,
        _ => return Some(false),
    };
    match args.get(options) {
        Some(Runtime::Record(record)) => record.written().and_then(written_trial),
        Some(value) => written_trial(value),
        None => Some(false),
    }
}

fn written_trial(options: &Runtime<'_>) -> Option<bool> {
    match options {
        Runtime::Options { trial, .. } | Runtime::ContainerWithFixture { trial, .. } => *trial,
        Runtime::Absent => Some(false),
        _ => None,
    }
}

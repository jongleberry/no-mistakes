//! Reads Turbo's authored input lists.

use super::unanalyzable_warning;
use no_mistakes_core::tests::Warning;
use serde_json::{Map, Value};

/// One authored input list. `unreadable` holds anything that is not a string, such as Turbo's
/// structured inputs.
pub(super) struct InputList {
    pub(super) strings: Vec<String>,
    pub(super) unreadable: bool,
}

pub(super) fn task_inputs(
    task: &Map<String, Value>,
    file: &str,
    task_name: &str,
    warnings: &mut Vec<Warning>,
) -> InputList {
    let mut list = match task.get("inputs") {
        // An empty list means the default: every file in the package.
        Some(value) if !value.as_array().is_some_and(Vec::is_empty) => {
            input_list(value, file, &format!("tasks.{task_name}.inputs"), warnings)
        }
        _ => InputList {
            strings: vec!["$TURBO_DEFAULT$".to_string()],
            unreadable: false,
        },
    };
    // Turbo hashes the whole package for `""` here, so it is not skipped like a blank entry
    // elsewhere.
    for entry in list.strings.iter_mut().filter(|entry| entry.is_empty()) {
        warnings.push(unanalyzable_warning(
            file,
            format!("an empty task input in `{file}` names every package file; selecting them"),
        ));
        "**".clone_into(entry);
    }
    list
}

pub(super) fn input_list(
    value: &Value,
    file: &str,
    field: &str,
    warnings: &mut Vec<Warning>,
) -> InputList {
    // Turbo rejects a value that is not a list, so it names no inputs.
    let Some(items) = value.as_array() else {
        warnings.push(unanalyzable_warning(
            file,
            format!("expected array for `{field}` in `{file}`"),
        ));
        return InputList {
            strings: Vec::new(),
            unreadable: false,
        };
    };
    let strings: Vec<String> = items
        .iter()
        .filter_map(|item| item.as_str().map(str::to_string))
        .collect();
    let unreadable = strings.len() < items.len();
    if unreadable {
        warnings.push(unanalyzable_warning(
            file,
            format!("unsupported non-string entry in `{field}` of `{file}`; selecting every file"),
        ));
    }
    InputList {
        strings,
        unreadable,
    }
}

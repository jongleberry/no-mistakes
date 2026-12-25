//! Reading `rootDir` from a JSON Jest config with the planner's own JSON
//! reader semantics: valid JSON object or nothing.

use super::RootDirReading;

/// The `rootDir` of a `jest.config.json` source. JSON is data, so the value
/// is either a string or unreadable; a file that does not parse is
/// unreadable, never "no `rootDir`".
pub(crate) fn read_json_root_dir(source: &str) -> RootDirReading {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(source) else {
        return RootDirReading::Unreadable { line: 1 };
    };
    let Some(object) = value.as_object() else {
        return RootDirReading::Unreadable { line: 1 };
    };
    match object.get("rootDir") {
        None => RootDirReading::Absent,
        Some(serde_json::Value::String(root_dir)) => RootDirReading::Literal(root_dir.clone()),
        Some(_) => RootDirReading::Unreadable { line: 1 },
    }
}

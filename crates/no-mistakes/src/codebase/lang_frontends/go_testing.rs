use super::LangFactMap;
use std::path::Path;

/// Whether `go test` discovers this package-level function in a `_test.go` file.
pub(crate) fn test_function(facts: &LangFactMap, file: &Path, name: &str) -> bool {
    if !file
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.ends_with("_test.go"))
        || !runner_name(name)
    {
        return false;
    }
    facts
        .files
        .get(file)
        .and_then(|file| file.go_names.as_ref())
        .is_some_and(|symbols| symbols.declarations.contains(name))
}

fn runner_name(name: &str) -> bool {
    ["Test", "Benchmark", "Example", "Fuzz"]
        .iter()
        .any(|prefix| {
            name.strip_prefix(prefix)
                .is_some_and(|rest| rest.chars().next().map_or(true, |ch| !ch.is_lowercase()))
        })
}

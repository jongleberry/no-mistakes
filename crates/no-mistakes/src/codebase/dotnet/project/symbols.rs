use std::collections::BTreeSet;

// The outer evaluation of a multi-target build cannot decide which
// framework-specific symbols are active in each inner build.
pub(super) fn evaluated(properties: Option<&serde_json::Value>) -> Option<BTreeSet<String>> {
    let properties = properties?;
    if properties
        .get("TargetFrameworks")
        .and_then(|v| v.as_str())
        .is_some_and(|s| !s.is_empty())
    {
        return None;
    }
    let value = properties.get("DefineConstants")?.as_str()?;
    Some(
        value
            .split([';', ',', ' '])
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect(),
    )
}

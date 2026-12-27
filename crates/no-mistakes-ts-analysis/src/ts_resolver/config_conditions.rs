fn resolution_supports_custom_conditions(mode: Option<&str>) -> bool {
    mode.is_some_and(|mode| {
        mode.eq_ignore_ascii_case("bundler")
            || mode.eq_ignore_ascii_case("node16")
            || mode.eq_ignore_ascii_case("nodenext")
    })
}

fn parse_custom_conditions(conditions: &serde_json::Value) -> Vec<String> {
    let Some(values) = conditions.as_array() else {
        return Vec::new();
    };
    values
        .iter()
        .map(|value| value.as_str().map(ToOwned::to_owned))
        .collect::<Option<Vec<_>>>()
        .unwrap_or_default()
}

fn read_custom_conditions(config: &serde_json::Value) -> Option<Vec<String>> {
    config
        .get("compilerOptions")
        .and_then(serde_json::Value::as_object)
        .and_then(|options| options.get("customConditions"))
        .map(parse_custom_conditions)
}

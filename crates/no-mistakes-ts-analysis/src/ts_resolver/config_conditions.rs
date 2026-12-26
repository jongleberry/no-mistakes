fn resolution_supports_custom_conditions(mode: Option<&str>) -> bool {
    mode.is_some_and(|mode| {
        mode.eq_ignore_ascii_case("bundler")
            || mode.eq_ignore_ascii_case("node16")
            || mode.eq_ignore_ascii_case("nodenext")
    })
}

fn read_custom_conditions(config: &serde_json::Value, path: &Path) -> Result<Option<Vec<String>>> {
    let Some(conditions) = config
        .get("compilerOptions")
        .and_then(serde_json::Value::as_object)
        .and_then(|options| options.get("customConditions"))
    else {
        return Ok(None);
    };
    parse_custom_conditions(conditions, path)
        .map(Some)
        .map_err(anyhow::Error::msg)
}

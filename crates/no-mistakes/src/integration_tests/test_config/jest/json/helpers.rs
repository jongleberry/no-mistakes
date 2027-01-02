fn parse_json_mapper(mapper: &Value) -> Result<Vec<(String, Vec<String>)>> {
    let map_obj = mapper
        .as_object()
        .ok_or_else(|| anyhow::anyhow!("expected object for Jest `moduleNameMapper`"))?;
    let mut entries = Vec::with_capacity(map_obj.len());
    for (pattern, target) in map_obj {
        entries.push((
            pattern.clone(),
            json_string_or_array(target, "moduleNameMapper")?,
        ));
    }
    Ok(entries)
}

fn parse_json_projects(projects: &Value, path: &Path) -> Result<Vec<JestProjectEntry>> {
    let items = projects
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("expected array for Jest `projects`"))?;
    let mut parsed_projects = Vec::with_capacity(items.len());
    for item in items {
        if let Some(path_str) = item.as_str() {
            parsed_projects.push(JestProjectEntry::Path(path_str.to_string()));
        } else if let Some(child_obj) = item.as_object() {
            parsed_projects.push(JestProjectEntry::Inline(Box::new(parse_json_object(
                child_obj, path,
            )?)));
        } else {
            parsed_projects.push(JestProjectEntry::Dynamic { line: 1 });
        }
    }
    Ok(parsed_projects)
}

fn parse_display_name(value: &Value) -> Option<String> {
    value.as_str().map(str::to_string).or_else(|| {
        value
            .as_object()
            .and_then(|obj| obj.get("name"))
            .and_then(Value::as_str)
            .map(str::to_string)
    })
}

fn json_string_array(value: &Value, field: &str) -> Result<Vec<String>> {
    let items = value
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("expected string array for Jest `{field}`"))?;
    items
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_string)
                .ok_or_else(|| anyhow::anyhow!("expected string in Jest `{field}`"))
        })
        .collect()
}

fn json_string_or_array(value: &Value, field: &str) -> Result<Vec<String>> {
    if let Some(text) = value.as_str() {
        return Ok(vec![text.to_string()]);
    }
    json_string_array(value, field)
}

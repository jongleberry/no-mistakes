fn parse_json_environment(object: &Map<String, Value>, path: &Path, options: &mut JestRawOptions) {
    if let Some(value) = object.get("testEnvironment") {
        options.test_environment = value.as_str().map_or_else(
            || unreadable_json(path),
            |environment| known_json(environment.to_string(), path),
        );
    }
    let Some(settings) = object.get("testEnvironmentOptions") else {
        return;
    };
    let Some(settings) = settings.as_object() else {
        options.custom_export_conditions = unreadable_json(path);
        return;
    };
    options.custom_export_conditions = if let Some(conditions) =
        settings.get("customExportConditions")
    {
        json_string_array(conditions, "testEnvironmentOptions.customExportConditions").map_or_else(
            |_| unreadable_json(path),
            |conditions| known_json(conditions, path),
        )
    } else {
        JestOption::Absent
    };
}

fn known_json<T>(value: T, path: &Path) -> JestOption<T> {
    JestOption::Known {
        value,
        path: path.to_path_buf(),
        line: 1,
    }
}

fn unreadable_json<T>(path: &Path) -> JestOption<T> {
    JestOption::Unreadable {
        path: path.to_path_buf(),
        line: 1,
    }
}

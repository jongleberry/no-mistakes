fn extends_values(value: &serde_json::Value, path: &Path) -> Result<Vec<String>, String> {
    match value.get("extends") {
        None => Ok(Vec::new()),
        Some(serde_json::Value::String(value)) => Ok(vec![value.clone()]),
        Some(serde_json::Value::Array(values)) => values.iter().map(|value| value.as_str()
            .map(ToString::to_string)
            .ok_or_else(|| format!("{} extends array contains a non-string entry; TypeScript rejects this configuration", path.display()))).collect(),
        Some(value) => Err(format!("{} extends must be a string or array of strings, got {value}", path.display())),
    }
}

fn parse_paths(value: &serde_json::Value, config_dir: &Path) -> Result<Vec<(String, Vec<String>)>, String> {
    let paths = value.as_object().ok_or_else(|| "compilerOptions.paths must be an object".to_string())?;
    paths.iter().map(|(pattern, replacements)| {
        let replacements = replacements.as_array().ok_or_else(|| {
            format!("compilerOptions.paths.{pattern} must be an array of strings")
        })?;
        let parsed = replacements.iter().map(|replacement| replacement.as_str()
            .map(|replacement| expand_config_dir(replacement, config_dir))
            .ok_or_else(|| format!("compilerOptions.paths.{pattern} must be an array of strings")))
            .collect::<Result<Vec<_>, _>>()?;
        Ok((pattern.clone(), parsed))
    }).collect()
}

fn config_relative_path(value: &serde_json::Value, dir: &Path, config_dir: &Path, label: &str) -> Result<PathBuf, String> {
    let value = value.as_str().ok_or_else(|| format!("{label} must be a string"))?;
    Ok(resolve_config_path(value, dir, config_dir))
}

/// An ordinary relative value starts at `dir`, the folder of the config that
/// holds it. `${configDir}` is expanded before the path is normalized, so that a
/// `..` after it cannot remove it.
fn resolve_config_path(value: &str, dir: &Path, config_dir: &Path) -> PathBuf {
    if !value.contains(CONFIG_DIR) {
        return normalize_path(&dir.join(value));
    }
    normalize_path(Path::new(&expand_config_dir(value, config_dir)))
}

fn patterns(value: &serde_json::Value, path: &Path, label: &str, dir: &Path, config_dir: &Path) -> Result<Vec<PatternInput>, String> {
    Ok(string_list(value, path, label)?.into_iter().map(|value| {
        let (base, value) = match value.strip_prefix(CONFIG_DIR) {
            // The folder becomes `base`, so that its name is not glob syntax.
            Some("") => (config_dir, ".".to_owned()),
            Some(below) if below.starts_with('/') => (config_dir, format!(".{below}")),
            _ => (dir, expand_config_dir(&value, config_dir)),
        };
        PatternInput { base: base.to_path_buf(), value }
    }).collect())
}

fn string_list(value: &serde_json::Value, path: &Path, label: &str) -> Result<Vec<String>, String> {
    let values = value.as_array().ok_or_else(|| format!("{} {label} must be an array of strings", path.display()))?;
    values.iter().map(|value| value.as_str().map(ToString::to_string)
        .ok_or_else(|| format!("{} {label} must be an array of strings", path.display()))).collect()
}

fn reference_values(value: &serde_json::Value, path: &Path) -> Result<Vec<String>, String> {
    let values = value.as_array().ok_or_else(|| format!("{} references must be an array", path.display()))?;
    values.iter().map(|value| match value {
        serde_json::Value::String(value) => Ok(value.clone()),
        serde_json::Value::Object(value) => value.get("path").and_then(serde_json::Value::as_str)
            .map(ToString::to_string)
            .ok_or_else(|| format!("{} references entries require a string path", path.display())),
        _ => Err(format!("{} references entries require a path", path.display())),
    }).collect()
}

fn default_excludes(dir: &Path) -> Vec<PatternInput> {
    ["node_modules", "bower_components", "jspm_packages"].into_iter().map(|value| PatternInput {
        base: dir.to_path_buf(), value: value.to_string(),
    }).collect()
}

const CONFIG_DIR: &str = "${configDir}";

/// `${configDir}` is the folder of the config that is loaded as a project,
/// also in a value that one of its bases holds.
fn expand_config_dir(value: &str, config_dir: &Path) -> String {
    // A bare file name has an empty parent, which would leave a rooted path.
    let config_dir = if config_dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        config_dir
    };
    RepoPath::expand_native_dir_placeholder(value, CONFIG_DIR, config_dir)
}

impl EffectiveConfig {
    fn effective_custom_conditions(&self) -> Vec<String> {
        if self.custom_conditions_shadowed
            || !resolution_supports_custom_conditions(self.resolved_mode())
        {
            return Vec::new();
        }
        self.custom_conditions.clone().unwrap_or_default()
    }

    fn possible_custom_conditions(&self) -> Vec<String> {
        let Some(conditions) = self.custom_conditions.as_ref().filter(|c| !c.is_empty()) else {
            return Vec::new();
        };
        let mode = self.resolved_mode();
        if (!self.custom_conditions_shadowed && mode.is_some())
            || (mode.is_some() && !resolution_supports_custom_conditions(mode))
        {
            return Vec::new();
        }
        conditions.clone()
    }
}

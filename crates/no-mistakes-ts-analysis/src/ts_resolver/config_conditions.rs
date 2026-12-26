fn custom_conditions_enabled(module: Option<&str>, module_resolution: Option<&str>) -> bool {
    if let Some(resolution) = module_resolution {
        return ["bundler", "node16", "nodenext"]
            .iter()
            .any(|mode| resolution.eq_ignore_ascii_case(mode));
    }
    let module = module.unwrap_or_default();
    !["none", "amd", "umd", "system"]
        .iter()
        .any(|legacy| module.eq_ignore_ascii_case(legacy))
}

#[derive(Clone, Default)]
struct ConditionOptions {
    custom_conditions: Option<Vec<String>>,
    module: Option<Option<String>>,
    module_resolution: Option<Option<String>>,
}

impl ConditionOptions {
    fn overlay(&mut self, later: Self) {
        if later.custom_conditions.is_some() {
            self.custom_conditions = later.custom_conditions;
        }
        if later.module.is_some() {
            self.module = later.module;
        }
        if later.module_resolution.is_some() {
            self.module_resolution = later.module_resolution;
        }
    }

    fn read(&mut self, config: &serde_json::Value, path: &Path) -> Result<()> {
        let Some(options) = config
            .get("compilerOptions")
            .and_then(serde_json::Value::as_object)
        else {
            return Ok(());
        };
        let mut own = Self::default();
        if let Some(conditions) = options.get("customConditions") {
            own.custom_conditions =
                Some(parse_custom_conditions(conditions, path).map_err(anyhow::Error::msg)?);
        }
        if let Some(module) = options.get("module") {
            own.module = parse_optional_mode(module);
        }
        if let Some(resolution) = options.get("moduleResolution") {
            own.module_resolution = parse_optional_mode(resolution);
        }
        self.overlay(own);
        Ok(())
    }

    fn effective_conditions(&self) -> Vec<String> {
        let module = self.module.as_ref().and_then(|value| value.as_deref());
        let resolution = self
            .module_resolution
            .as_ref()
            .and_then(|value| value.as_deref());
        if !custom_conditions_enabled(module, resolution) {
            return Vec::new();
        }
        self.custom_conditions.clone().unwrap_or_default()
    }
}

fn parse_optional_mode(value: &serde_json::Value) -> Option<Option<String>> {
    match value {
        serde_json::Value::Null => Some(None),
        serde_json::Value::String(parsed) => Some(Some(parsed.to_ascii_lowercase())),
        _ => None,
    }
}

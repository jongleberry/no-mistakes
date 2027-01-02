use super::{ConfigValue, SvelteKitConfig};

impl SvelteKitConfig {
    pub fn with_unreadable_reason(mut self, reason: String) -> Self {
        self.unreadable_reason = Some(reason);
        self
    }

    pub fn has_custom_routing(&self) -> bool {
        self.unreadable_config.is_some()
            || !matches!(self.src_dir, ConfigValue::Absent)
            || !matches!(self.routes_dir, ConfigValue::Absent)
            || !matches!(self.base_path, ConfigValue::Absent)
            || !matches!(self.hooks_server, ConfigValue::Absent)
            || !matches!(self.hooks_client, ConfigValue::Absent)
            || !matches!(self.hooks_universal, ConfigValue::Absent)
            || !matches!(self.params_dir, ConfigValue::Absent)
            || !matches!(self.extensions, ConfigValue::Absent)
            || !matches!(self.module_extensions, ConfigValue::Absent)
    }

    pub fn component_extensions_unreadable(&self) -> bool {
        self.unreadable_config.is_some() || matches!(self.extensions, ConfigValue::Unreadable(_))
    }

    pub fn module_extensions_unreadable(&self) -> bool {
        self.unreadable_config.is_some()
            || matches!(self.module_extensions, ConfigValue::Unreadable(_))
    }

    pub fn warning_summary(&self, rel_config_path: &str) -> Option<String> {
        let line = self
            .unreadable_config
            .or_else(|| self.routes_dir.unreadable_line())
            .or_else(|| self.src_dir.unreadable_line())
            .or_else(|| self.base_path.unreadable_line())
            .or_else(|| self.hooks_server.unreadable_line())
            .or_else(|| self.hooks_client.unreadable_line())
            .or_else(|| self.hooks_universal.unreadable_line())
            .or_else(|| self.params_dir.unreadable_line())
            .or_else(|| self.extensions.unreadable_line())
            .or_else(|| self.module_extensions.unreadable_line())?;
        if let Some(reason) = &self.unreadable_reason {
            return Some(format!(
                "{rel_config_path}:{line}: {reason}; widening route matching so no page is dropped."
            ));
        }
        Some(format!(
            "{rel_config_path}:{line}: could not read SvelteKit routing settings statically; widening route matching so no page is dropped."
        ))
    }
}

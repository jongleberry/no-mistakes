use super::{sorted_unique, EmbeddedSqlOptions, DEFAULT_EXECUTOR_NAMES};

impl EmbeddedSqlOptions {
    /// Extend the standard executor imports while retaining all defaults.
    pub fn with_extra_executor_names(mut self, extras: Option<&[String]>) -> Self {
        if let Some(extras) = extras {
            self.executor_names
                .extend(DEFAULT_EXECUTOR_NAMES.iter().map(|name| (*name).into()));
            self.executor_names.extend_from_slice(extras);
            self.executor_names.sort();
            self.executor_names.dedup();
        }
        self
    }

    /// Remove intentionally excluded imports after replacement or extension.
    pub fn with_exclude_executor_names(mut self, exclusions: &[String]) -> Self {
        self.exclude_executor_names = sorted_unique(exclusions);
        self.executor_names
            .retain(|name| !exclusions.contains(name));
        self
    }

    pub fn is_callable_export(&self, name: &str) -> bool {
        DEFAULT_EXECUTOR_NAMES.contains(&name)
            || self
                .executor_names
                .iter()
                .any(|candidate| candidate == name)
            || self
                .executor_factory_names
                .iter()
                .any(|candidate| candidate == name)
    }

    pub fn selects_executor_name(&self, name: &str) -> bool {
        self.executor_names
            .iter()
            .any(|candidate| candidate == name)
            || (self.uses_legacy_executor_defaults()
                && !self.import_specifier.is_empty()
                && DEFAULT_EXECUTOR_NAMES.contains(&name))
    }

    pub fn has_selected_executor_names(&self) -> bool {
        !self.executor_names.is_empty()
            || (self.uses_legacy_executor_defaults() && !self.import_specifier.is_empty())
    }

    pub fn uses_legacy_executor_defaults(&self) -> bool {
        self.executor_names.is_empty() && self.exclude_executor_names.is_empty()
    }

    pub fn selects_executors(&self) -> bool {
        !self.executor_names.is_empty()
            || !self.executor_factory_names.is_empty()
            || !self.executor_type_names.is_empty()
    }
}

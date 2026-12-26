//! The Docker daemon and client configuration one command selects.

/// Each selector is independent: a command-line option replaces the same
/// environment variable or an earlier option instead of adding a second one.
#[derive(Clone, Default)]
pub(in crate::container_image_policy::workflow::run) struct DockerTarget {
    config: Selector,
    host: Selector,
    context: Selector,
}

#[derive(Clone, Default)]
enum Selector {
    #[default]
    Unset,
    Named(String),
    Unknown,
}

impl DockerTarget {
    pub(super) fn select(mut self, option: &str, value: Option<&str>) -> Self {
        let selector = match option {
            "--context" => &mut self.context,
            "--config" => &mut self.config,
            _ => &mut self.host,
        };
        *selector = match value {
            Some(value) if !value.contains("${{") => Selector::Named(value.to_owned()),
            _ => Selector::Unknown,
        };
        self
    }

    pub(in crate::container_image_policy::workflow::run) fn unknown_execution(&mut self) {
        self.host = Selector::Unknown;
    }

    pub(super) fn unknown(&mut self, option: &str) {
        match option {
            "--context" => self.context = Selector::Unknown,
            "--config" => self.config = Selector::Unknown,
            _ => self.host = Selector::Unknown,
        }
    }

    pub(in crate::container_image_policy::workflow::run) fn uses_default_context(&self) -> bool {
        matches!(self.context, Selector::Unset) && matches!(self.host, Selector::Unset)
    }

    pub(in crate::container_image_policy::workflow::run) fn key(&self) -> Option<String> {
        let mut parts = Vec::new();
        for (kind, selector) in [
            ("config", &self.config),
            ("host", &self.host),
            ("context", &self.context),
        ] {
            match selector {
                Selector::Unset => {}
                Selector::Named(value) => parts.push(format!("{kind}={value}")),
                Selector::Unknown => return None,
            }
        }
        Some(parts.join("\u{1f}"))
    }
}

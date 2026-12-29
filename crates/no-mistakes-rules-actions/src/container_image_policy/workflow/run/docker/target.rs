//! The Docker daemon and client configuration one command selects.

/// A command-line context outranks an environment host; otherwise a host
/// outranks a context. Other selectors replace the same environment variable
/// or an earlier option instead of adding a second one.
#[derive(Clone, Default)]
pub(in crate::container_image_policy::workflow::run) struct DockerTarget {
    config: Selector,
    host: Selector,
    context: Selector,
    host_from_command_line: bool,
    context_from_command_line: bool,
}

#[derive(Clone, Default)]
enum Selector {
    #[default]
    Unset,
    Named(String),
    Unknown,
    UnknownEnvironment(String),
}

pub(in crate::container_image_policy::workflow::run) const ENV_UNKNOWN_KEY_PART: &str =
    "\u{0}env-unknown\u{0}";

impl DockerTarget {
    pub(super) fn select(self, option: &str, value: Option<&str>) -> Self {
        self.select_source(option, value, false)
    }

    pub(super) fn select_environment(self, option: &str, value: Option<&str>) -> Self {
        self.select_source(option, value, true)
    }

    fn select_source(mut self, option: &str, value: Option<&str>, environment: bool) -> Self {
        let selector = match option {
            "--context" => &mut self.context,
            "--config" => &mut self.config,
            _ => &mut self.host,
        };
        *selector = match value {
            Some(value) if !value.contains("${{") => Selector::Named(value.to_owned()),
            _ => Selector::Unknown,
        };
        if matches!(option, "--host" | "-H") {
            self.host_from_command_line = !environment;
        }
        if option == "--context" {
            self.context_from_command_line = !environment;
        }
        self
    }

    pub(in crate::container_image_policy::workflow::run) fn unknown_execution(&mut self) {
        self.host = Selector::Unknown;
        self.context = Selector::Unknown;
    }

    pub(super) fn unknown_environment(&mut self, option: &str, revision: &str) {
        let selector = match option {
            "--context" => &mut self.context,
            "--config" => &mut self.config,
            _ => &mut self.host,
        };
        *selector = Selector::UnknownEnvironment(revision.to_owned());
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
        if self.context_from_command_line && self.host_from_command_line {
            return None;
        }
        // The built-in default context still reads its endpoint from DOCKER_HOST.
        let context_selects = self.context_from_command_line
            && !matches!(&self.context, Selector::Named(name) if name == "default");
        let host_selects = !context_selects && !matches!(self.host, Selector::Unset);
        let mut parts = Vec::new();
        for (kind, selector) in [
            ("config", &self.config),
            ("host", &self.host),
            ("context", &self.context),
        ] {
            if (context_selects && kind == "host") || (host_selects && kind == "context") {
                continue;
            }
            match selector {
                Selector::Unset => {}
                Selector::Named(value) => parts.push(format!("{kind}={value}")),
                Selector::UnknownEnvironment(revision) => {
                    parts.push(format!("{kind}{ENV_UNKNOWN_KEY_PART}{revision}"));
                }
                Selector::Unknown => return None,
            }
        }
        Some(parts.join("\u{1f}"))
    }
}

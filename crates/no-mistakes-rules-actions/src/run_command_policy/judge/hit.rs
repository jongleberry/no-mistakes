#[derive(Debug, PartialEq)]
pub(in crate::run_command_policy) struct Hit {
    pub(in crate::run_command_policy) line: usize,
    pub(in crate::run_command_policy) kind: HitKind,
}

#[derive(Debug, PartialEq)]
pub(in crate::run_command_policy) enum HitKind {
    MissingRequired {
        command: String,
        required: String,
        policy_message: Option<String>,
    },
    MissingAnyRequired {
        command: String,
        alternatives: Vec<String>,
        policy_message: Option<String>,
    },
    MissingEnv {
        command: String,
        name: String,
        policy_message: Option<String>,
    },
    ForbiddenArg {
        command: String,
        argument: String,
        pattern: String,
        policy_message: Option<String>,
    },
    Unwrapped {
        command: String,
        wrapper: String,
        /// Why the command is not under the wrapper, when a bare name is not
        /// the whole story.
        reason: Option<String>,
        /// The name an `except` entry needs, when one can excuse the command.
        except: Option<String>,
    },
    /// The step starts more wrapped commands in turn than `maxPerStep`.
    OverLimit {
        wrapper: String,
        max: usize,
        /// Whether a path over the limit exists, or only may exist.
        certain: bool,
    },
    Unanalyzable {
        token: String,
        detail: String,
    },
}

impl HitKind {
    pub(in crate::run_command_policy) fn has_policy_message(&self) -> bool {
        match self {
            Self::MissingRequired { policy_message, .. }
            | Self::MissingAnyRequired { policy_message, .. }
            | Self::MissingEnv { policy_message, .. }
            | Self::ForbiddenArg { policy_message, .. } => policy_message.is_some(),
            Self::Unwrapped { .. } | Self::OverLimit { .. } | Self::Unanalyzable { .. } => false,
        }
    }
}

impl Hit {
    /// Whether this is a diagnostic instead of a finding.
    pub(in crate::run_command_policy) fn is_unanalyzable(&self) -> bool {
        matches!(
            self.kind,
            HitKind::Unanalyzable { .. } | HitKind::OverLimit { certain: false, .. }
        )
    }

    pub(in crate::run_command_policy) fn token(&self) -> Option<&str> {
        match &self.kind {
            HitKind::MissingRequired { command, .. }
            | HitKind::MissingAnyRequired { command, .. }
            | HitKind::MissingEnv { command, .. } => command.split_whitespace().next(),
            HitKind::Unwrapped { command, .. } => Some(command.as_str()),
            HitKind::OverLimit { wrapper, .. } => Some(wrapper.as_str()),
            HitKind::ForbiddenArg { argument, .. } => Some(argument.as_str()),
            HitKind::Unanalyzable { token, .. } => (!token.is_empty()).then_some(token.as_str()),
        }
    }
}

use crate::config::v2::{schema::RuleDef, NoMistakesConfig, Unanalyzable};

/// Application identity is recorded during evaluation. A non-empty `label` includes the configured message prefix.
#[derive(Clone, Default)]
pub struct QueryApplication {
    pub(crate) index: usize,
    pub(crate) label: String,
    pub(crate) channel: GapChannel,
}

#[derive(Clone, Copy, Default)]
pub(crate) enum GapChannel {
    #[default]
    Any,
    Fixed(bool),
    RuleSeverity,
}

impl GapChannel {
    pub(crate) fn matches(self, blocking: bool, rule: &str, config: &NoMistakesConfig) -> bool {
        match self {
            Self::Any => true,
            Self::Fixed(expected) => expected == blocking,
            Self::RuleSeverity => !config.rule_is_advisory(rule) == blocking,
        }
    }
}

impl QueryApplication {
    pub fn direct(
        config: &NoMistakesConfig,
        rule: &RuleDef,
        index: usize,
        policy: Unanalyzable,
    ) -> Self {
        let multiple = config.rule_applications(&rule.rule).len() > 1;
        let blocking = matches!(policy, Unanalyzable::Report | Unanalyzable::Error)
            && !config.rule_is_advisory(&rule.rule);
        Self {
            index,
            label: rule.with_message(Self::label(index, rule.name.as_deref(), multiple)),
            channel: multiple
                .then_some(blocking)
                .map_or(GapChannel::Any, GapChannel::Fixed),
        }
    }

    pub fn indexed(index: usize) -> Self {
        Self {
            index,
            channel: GapChannel::RuleSeverity,
            ..Self::default()
        }
    }

    pub(crate) fn verdict(index: usize, label: String) -> Self {
        Self {
            index,
            label,
            channel: GapChannel::Fixed(false),
        }
    }

    pub(crate) fn label(index: usize, name: Option<&str>, multiple: bool) -> String {
        match (multiple, name) {
            (true, Some(name)) => format!("application {name:?} (#{}): ", index + 1),
            (true, None) => format!("application #{}: ", index + 1),
            (false, Some(name)) => format!("application {name:?}: "),
            (false, None) => String::new(),
        }
    }
}

use crate::config::source_locations::ConfigPath;
use crate::config::v2::schema::RuleDef;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use locations::display_config_path;
use std::collections::BTreeSet;
use std::path::Path;

pub(crate) use no_mistakes_rule_kernel::validate_options::{finish, format_invalid_option};
use no_mistakes_rule_kernel::validate_options::{semantic_option_path, NoOptions};

mod allow_shrink;
pub use allow_shrink::validate as validate_allow_shrink;
mod applications;
#[doc(hidden)]
pub use applications::collect_config_errors;
pub(super) use applications::{indexed_rule_applications, push_application_errors};

mod compiled;
mod compiled_misc;
mod locations;
mod message;
mod no_options;
mod postgres;
mod postgres_compiled;
mod postgres_dispatch;
mod rule_paths;
mod selectors;
mod standard;
mod targets;
mod workflow;

mod session;

pub(in crate::codebase::rules) use postgres_dispatch::validate_postgres_rule;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
use postgres_dispatch::POSTGRES_VALIDATORS;

pub use session::validate_rule_options_for_session;
#[doc(hidden)]
pub fn validate_low_alias(rule: &RuleDef) -> Result<()> {
    crate::config::v2::validate_low_alias(rule)
}
pub use targets::rule_target_errors;
pub(super) use targets::ASSERT_NO_FETCH;

pub type ValidationContext<'a> =
    no_mistakes_rule_kernel::validate_options::ValidationContext<'a, NoMistakesConfig>;
type RuleValidator =
    no_mistakes_rule_kernel::validate_options::RuleValidator<RuleDef, NoMistakesConfig>;

fn decode<T: for<'de> serde::Deserialize<'de> + Default>(
    rule: &RuleDef,
    _context: &ValidationContext<'_>,
) -> Result<()> {
    rule.strict_rule_options::<T>().map(drop)
}

const VALIDATORS: &[&[RuleValidator]] = &[
    compiled::VALIDATORS,
    compiled_misc::VALIDATORS,
    selectors::VALIDATORS,
    rule_paths::VALIDATORS,
    workflow::VALIDATORS,
    standard::VALIDATORS,
    no_options::VALIDATORS,
];

pub fn validate_rule_options(
    root: &Path,
    config_path: &Path,
    config: &NoMistakesConfig,
    location: &dyn Fn(&ConfigPath) -> Option<(std::path::PathBuf, usize)>,
) -> Result<()> {
    let mut errors = Vec::new();
    for (index, rule) in config
        .rules
        .iter()
        .enumerate()
        .filter(|(_, rule)| rule.enabled)
    {
        let app = ConfigPath::default().key("rules").index(index);
        let stamp = |option: &ConfigPath, message: String| {
            let mut key = app.clone();
            for segment in option.as_slice() {
                key = match segment {
                    crate::config::source_locations::Segment::Key(key_name) => key.key(key_name),
                    crate::config::source_locations::Segment::Index(index) => key.index(*index),
                };
            }
            let mut source = location(&key);
            while source.is_none() && key != app {
                key.pop();
                source = location(&key);
            }
            let (path, line) = source.unwrap_or_else(|| (config_path.to_path_buf(), 1));
            let display = display_config_path(root, &path);
            format!("{display}:{line}: {message}")
        };
        if let Some(error) = message::unused_message(rule) {
            errors.push(stamp(&ConfigPath::default().key("message"), error));
        }
        for (path, detail) in rule_target_errors(config, rule) {
            let message = format!("rules[{index}] (rule `{}`) {detail}", rule.rule);
            errors.push(stamp(&path, message));
        }
        match config
            .requested_rule_analysis(rule)
            .and_then(|_| application_errors(root, config, rule))
        {
            Ok(messages) => errors.extend(
                messages
                    .into_iter()
                    .map(|message| stamp(&semantic_option_path(&message), message)),
            ),
            Err(error) => {
                let message = format!("{error:#}");
                let option = error
                    .downcast_ref::<crate::config::v2::schema::OptionLocation>()
                    .map(|error| error.path.clone())
                    .unwrap_or_else(|| semantic_option_path(&message));
                let message = if message.contains(&rule.rule) {
                    message
                } else {
                    format!("invalid options for rule `{}`: {message}", rule.rule)
                };
                errors.push(stamp(&option, message));
            }
        }
    }
    finish(errors)
}

pub(super) fn application_errors(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
) -> Result<BTreeSet<String>> {
    let context = ValidationContext { root, config };
    if let Some(result) = (super::rule_set::postgres().validate)(rule, &context) {
        return result;
    }
    match rule.rule.as_str() {
        super::GITHUB_ACTIONS_ACTION_INPUT_POLICY => {
            super::github_actions_action_input_policy::collect_application_errors(
                root, config, rule,
            )
        }
        super::GITHUB_ACTIONS_CACHE_KEY_POLICY => {
            super::github_actions_cache_key_policy::collect_application_errors(root, config, rule)
        }
        super::GITHUB_ACTIONS_NO_REQUIRED_PR_PATH_FILTERS => {
            super::github_actions_no_required_pr_path_filters::collect_application_errors(
                root, config, rule,
            )
        }
        super::VITEST_DEFAULT_EXCLUDES => {
            super::vitest_default_excludes::collect_application_errors(root, config, rule)
        }
        super::QUEUE_RATE_LIMIT_ERROR_DELAY => {
            super::queue_rate_limit_error_delay::collect_application_errors(rule)
        }
        _ => {
            let validate = VALIDATORS
                .iter()
                .flat_map(|group| group.iter())
                .find_map(|(id, validate)| (*id == rule.rule).then_some(*validate))
                .ok_or_else(|| {
                    anyhow::anyhow!(
                        "internal error: rule `{}` has no registered option validator",
                        rule.rule
                    )
                })?;
            validate(rule, &context)?;
            Ok(BTreeSet::new())
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;

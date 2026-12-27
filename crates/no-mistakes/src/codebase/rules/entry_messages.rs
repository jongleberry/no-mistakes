//! Adds the configured `message` of a rule entry to findings whose rule does not
//! record which entry reported them.
use super::path_filter::RulePathFilter;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use std::collections::BTreeMap;
use std::path::Path;

pub(crate) mod self_prefixed;
pub use self_prefixed::applies_entry_message_itself;

struct Entry<'a> {
    rule: &'a RuleDef,
    scope: RulePathFilter,
}

pub struct EntryMessages<'a>(BTreeMap<&'a str, Vec<Entry<'a>>>);

impl<'a> EntryMessages<'a> {
    pub fn new(root: &Path, config: &'a NoMistakesConfig) -> Result<Self> {
        let mut rules = BTreeMap::new();
        for rule in &config.rules {
            if rule.message.is_none() || rules.contains_key(rule.rule.as_str()) {
                continue;
            }
            let entries = config
                .rule_applications(&rule.rule)
                .into_iter()
                .map(|rule| {
                    let scope = RulePathFilter::new(root, config, rule)?;
                    Ok(Entry { rule, scope })
                })
                .collect::<Result<Vec<_>>>()?;
            rules.insert(rule.rule.as_str(), entries);
        }
        Ok(Self(rules))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn apply(&self, rule: &str, file: &str, text: &mut String) {
        if applies_entry_message_itself(rule) {
            return;
        }
        self.apply_unprefixed(rule, file, text);
    }

    pub fn apply_unprefixed(&self, rule: &str, file: &str, text: &mut String) {
        let Some(entries) = self.0.get(rule) else {
            return;
        };
        let shared = entries
            .iter()
            .all(|entry| entry.rule.message == entries[0].rule.message);
        let covering: Vec<_> = entries
            .iter()
            .filter(|entry| shared || entry.scope.is_match(Path::new(file)))
            .collect();
        // A finding can sit on a file outside every scope, such as the config file.
        let candidates = if covering.is_empty() {
            entries.iter().collect()
        } else {
            covering
        };
        let custom = |entry: &&Entry<'_>| {
            let mut options = entry.rule.option_messages().into_iter();
            options.any(|message| text.contains(message))
        };
        if candidates.iter().any(custom) {
            return;
        }
        let mut messages: Vec<&str> = Vec::new();
        for entry in candidates {
            // An entry without a message may have reported it, so claim nothing.
            let Some(message) = entry.rule.message.as_deref().map(str::trim_ascii) else {
                return;
            };
            if !messages.contains(&message) {
                messages.push(message);
            }
        }
        for message in messages.into_iter().rev() {
            *text = with_message(Some(message), std::mem::take(text));
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(feature = "test-support")]
pub fn self_prefixed_rules() -> &'static [&'static str] {
    self_prefixed::SELF_PREFIXED_RULES
}

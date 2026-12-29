use super::ConfigAnchor;
use crate::codebase::ts_source::SourceStore;
use crate::config::source_locations::{ConfigLocations, ConfigPath};
use crate::config::v2::schema::RuleDef;
use crate::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::config_entries::{ConfigEntries, Entry};
use std::path::Path;

/// The config lines of one rule application, for a rule crate that has no access to the config.
pub fn config_entries(
    root: &Path,
    config: &NoMistakesConfig,
    sources: &SourceStore,
    rule: &RuleDef,
) -> ConfigEntries {
    ConfigAnchor::resolve(root, config, Some(sources), rule).entries()
}

/// The config file that holds one rule application.
pub(crate) fn config_file(root: &Path, config: &NoMistakesConfig, rule: &RuleDef) -> String {
    ConfigAnchor::resolve(root, config, None, rule).file
}

/// Like [`config_file`], but nothing for a config that no file declares.
pub(crate) fn loaded_config_file(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
) -> Option<String> {
    config.loaded_config_path.0.as_ref()?;
    Some(config_file(root, config, rule))
}

impl ConfigAnchor {
    /// The line of a nested option key, or of its nearest ancestor that is written out.
    pub(crate) fn nested_key_line(&self, keys: &[&str]) -> usize {
        self.nested_line(keys, |locations, path| locations.line(path))
    }

    /// The line of one scalar item in a nested list, or of the list itself.
    pub(crate) fn nested_value_line(&self, keys: &[&str], value: &str) -> usize {
        self.nested_line(keys, |locations, path| {
            locations
                .item_line(path, value)
                .or_else(|| locations.line(path))
        })
    }

    fn nested_line(
        &self,
        keys: &[&str],
        line: impl Fn(&ConfigLocations, &ConfigPath) -> Option<usize>,
    ) -> usize {
        let (Some(locations), Some(rule)) = (&self.locations, &self.rule_path) else {
            return 1;
        };
        let mut path = keys
            .iter()
            .fold(rule.clone().key("options"), |path, key| path.key(*key));
        loop {
            if let Some(line) = line(locations, &path) {
                return line;
            }
            if path.pop().is_none() {
                return 1;
            }
        }
    }

    #[doc(hidden)]
    pub fn entries(&self) -> ConfigEntries {
        let anchor = self.clone();
        ConfigEntries::new(move |option, entry| {
            let line = match entry {
                Entry::Item(index) => anchor.option_item_line(option, index),
                Entry::Key(key) => anchor.option_key_line(option, key),
                Entry::Nested { index, list, item } => {
                    anchor.nested_option_item_line(option, index, list, item)
                }
            };
            (anchor.file.clone(), line)
        })
    }
}

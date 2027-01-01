//! Rule applications declared in the config files of one revision.

use super::base::BaseFile;
use crate::config::rules::RuleDef;
use crate::config::rules::RuleOptions;
use anyhow::{bail, Context, Result};
use serde_yaml::Value;
use std::path::Path;

/// One enabled application of a rule, wherever it was declared.
#[derive(Debug, Clone, PartialEq)]
pub struct Application {
    pub name: Option<String>,
    /// Declaring file, relative to the check root, `/`-separated.
    pub file: String,
    /// Position among the enabled applications of this rule in `file`.
    pub ordinal: usize,
    pub options: RuleOptions,
}

/// Enabled applications of `rule_id` in every base file, root configs first.
///
/// A file under `.no-mistakes/rules/` is a bare list of rows; any other file
/// is a config document with a `rules:` list. A file that cannot be parsed is
/// an error, never an empty application list.
pub fn applications_in(
    files: &[BaseFile],
    rule_id: &str,
    explicit: bool,
) -> Result<Vec<Application>> {
    let mut found = Vec::new();
    for file in files {
        let value = parse_value(&file.source, Path::new(&file.path)).with_context(|| {
            format!(
                "parse config at the merge base while comparing allow lists for {rule_id} ({})",
                file.path
            )
        })?;
        // An explicit `--config` loads whole, so a file under `rules/` may hold a
        // `rules:` mapping; a discovered fragment must be a bare list.
        let bare = file.path.contains(".no-mistakes/rules/")
            && !(explicit && matches!(value, Value::Mapping(_)));
        let rows = if bare {
            value
        } else {
            match value {
                Value::Mapping(mut map) => map.remove("rules").unwrap_or(Value::Null),
                Value::Null => Value::Null,
                _ => bail!("config {} is not a mapping", file.path),
            }
        };
        let rows = match rows {
            Value::Sequence(rows) => rows,
            Value::Null => Vec::new(),
            _ => bail!("rules in {} is not a list", file.path),
        };
        let mut ordinal = 0;
        for row in rows {
            let enabled = row.get("enabled").and_then(Value::as_bool).unwrap_or(true);
            if !enabled || RuleDef::raw_id(|key| row.get(key)?.as_str()) != Some(rule_id) {
                continue;
            }
            found.push(Application {
                name: row.get("name").and_then(Value::as_str).map(str::to_string),
                file: file.path.clone(),
                ordinal,
                options: RuleOptions(row.get("options").cloned().unwrap_or(Value::Null)),
            });
            ordinal += 1;
        }
    }
    Ok(found)
}

fn parse_value(document: &str, path: &Path) -> Result<Value> {
    super::options::parse_value(document, path)
}

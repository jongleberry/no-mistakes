use anyhow::Result;
use serde::Deserialize;

mod loops;
mod runs;

pub use runs::check_parsed;

pub const RULE_ID: &str = "github-actions-no-poll-wait-job";

/// Polling findings require configured commands. Input diagnostics apply to every selected file.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Options {
    pub poll_commands: Vec<String>,
    pub ignore_for_loops: bool,
}

pub fn compile(opts: &Options) -> Result<Vec<Vec<String>>> {
    opts.poll_commands
        .iter()
        .map(|command| {
            let words: Vec<String> = command.split_whitespace().map(str::to_string).collect();
            if words.is_empty() {
                anyhow::bail!("{RULE_ID} pollCommands entries must name a command");
            }
            Ok(words)
        })
        .collect()
}

#[cfg(test)]
mod tests;

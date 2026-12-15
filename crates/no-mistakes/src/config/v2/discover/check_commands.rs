use super::{path_globs, NoMistakesConfig, Result};
use crate::config::source_locations::ConfigPath;

pub(super) fn validate(config: &NoMistakesConfig) -> Result<()> {
    for (index, command) in config.checks.commands.iter().enumerate() {
        for (field, patterns) in [
            ("include", &command.include),
            ("exclude", &command.exclude),
            ("entrypoints", &command.entrypoints),
        ] {
            path_globs::validate_globs(
                patterns,
                &format!("checks.commands[{index}].{field}"),
                |pattern| {
                    ConfigPath::default()
                        .key("checks")
                        .key("commands")
                        .index(index)
                        .key(field)
                        .index(pattern)
                },
            )?;
        }
        if command
            .command
            .first()
            .is_none_or(|executable| executable.trim().is_empty())
        {
            anyhow::bail!(
                "checks.commands[{index}].command must start with a non-blank executable token"
            );
        }
        if command.always && command.file_args != super::super::schema::CheckFileArgs::None {
            anyhow::bail!(
                "checks.commands[{index}].always runs once for the whole project, so file selection is invalid; set fileArgs: none"
            );
        }
        if command.always && (!command.include.is_empty() || !command.exclude.is_empty()) {
            anyhow::bail!(
                "checks.commands[{index}].always runs once for the whole project, so file selection is invalid; remove include and exclude"
            );
        }
        if command.always && !command.entrypoints.is_empty() {
            anyhow::bail!(
                "checks.commands[{index}].always runs once for the whole project, so file selection is invalid; remove entrypoints"
            );
        }
    }
    validate_supersedes(&config.checks.commands)
}

fn validate_supersedes(commands: &[super::super::schema::CheckCommandDef]) -> Result<()> {
    use super::super::schema::CheckFileArgs;
    use std::collections::{BTreeMap, BTreeSet};

    if commands.iter().all(|command| command.supersedes.is_empty()) {
        return Ok(());
    }
    let mut names = BTreeMap::new();
    let mut ambiguous = BTreeSet::new();
    for command in commands {
        if names.insert(command.name.as_str(), command).is_some() {
            ambiguous.insert(command.name.as_str());
        }
    }
    let mut owners = BTreeMap::new();
    for (index, command) in commands
        .iter()
        .enumerate()
        .filter(|(_, command)| !command.supersedes.is_empty())
    {
        if command.file_args != CheckFileArgs::None
            || command.name.is_empty()
            || ambiguous.contains(command.name.as_str())
        {
            anyhow::bail!(
                "checks.commands supersedes requires a unique named command with fileArgs: none"
            );
        }
        for name in &command.supersedes {
            let Some(target) = names.get(name.as_str()) else {
                anyhow::bail!("checks.commands supersedes references an unknown command: {name}");
            };
            if name.is_empty()
                || ambiguous.contains(name.as_str())
                || target.file_args != CheckFileArgs::None
                || !target.supersedes.is_empty()
            {
                anyhow::bail!("checks.commands supersedes target {name} must be a unique whole-project check without supersedes");
            }
            if let Some((previous, owner)) = owners.insert(name.as_str(), (index, &command.name)) {
                anyhow::bail!(
                    "checks.commands[{previous}].supersedes ({owner}) and checks.commands[{index}].supersedes ({}) both reference {name}. Remove one reference.",
                    command.name
                );
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "check_commands_tests.rs"]
mod tests;

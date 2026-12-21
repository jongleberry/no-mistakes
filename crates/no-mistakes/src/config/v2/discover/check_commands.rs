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
        if command.always && !command.task_inputs.is_empty() {
            anyhow::bail!(
                "checks.commands[{index}].always runs once for the whole project, so file selection is invalid; remove taskInputs"
            );
        }
        validate_task_inputs(&command.task_inputs, &format!("checks.commands[{index}]"))?;
    }
    validate_supersedes(&config.checks.commands)
}

pub(super) fn validate_task_inputs(
    task_inputs: &[super::super::schema::TaskInputRef],
    base: &str,
) -> Result<()> {
    for (index, entry) in task_inputs.iter().enumerate() {
        let prefix = format!("{base}.taskInputs[{index}]");
        match (&entry.turbo, &entry.nx) {
            (Some(turbo), None) => {
                if turbo.task.trim().is_empty() {
                    anyhow::bail!("{prefix}.turbo.task must not be blank");
                }
                for (field, value) in [
                    ("config", turbo.config.as_deref()),
                    ("package", turbo.package.as_deref()),
                    ("projectRoot", turbo.project_root.as_deref()),
                    ("packageConfig", turbo.package_config.as_deref()),
                ] {
                    if value.is_some_and(|text| text.trim().is_empty()) {
                        anyhow::bail!("{prefix}.turbo.{field} must not be blank");
                    }
                }
            }
            (None, Some(nx)) => {
                if nx.target.trim().is_empty() {
                    anyhow::bail!("{prefix}.nx.target must not be blank");
                }
                for (field, value) in [
                    ("config", nx.config.as_deref()),
                    ("project", nx.project.as_deref()),
                    ("projectRoot", nx.project_root.as_deref()),
                ] {
                    if value.is_some_and(|text| text.trim().is_empty()) {
                        anyhow::bail!("{prefix}.nx.{field} must not be blank");
                    }
                }
            }
            (Some(_), Some(_)) => {
                anyhow::bail!("{prefix} must specify either turbo or nx, not both");
            }
            (None, None) => {
                anyhow::bail!("{prefix} must specify either turbo or nx");
            }
        }
    }
    Ok(())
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

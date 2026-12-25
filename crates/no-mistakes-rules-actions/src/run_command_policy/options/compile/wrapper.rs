use super::{is_token, validate_command};
use crate::run_command_policy::options::{CompiledPolicy, CompiledWrapper, RequireWrapperOption};
use crate::run_command_policy::RULE_ID;
use anyhow::{bail, ensure, Result};

pub(super) fn compile(entry: RequireWrapperOption) -> Result<CompiledWrapper> {
    ensure!(
        is_token(&entry.command),
        "{RULE_ID}: options.requireWrapper.command must be a non-empty token without whitespace"
    );
    ensure!(
        entry.max_per_step != Some(0),
        "{RULE_ID}: options.requireWrapper.maxPerStep must be at least 1; remove it to set no limit"
    );
    let mut except = Vec::with_capacity(entry.except.len());
    for (index, command) in entry.except.into_iter().enumerate() {
        validate_command(&command, &format!("requireWrapper.except[{index}]"))?;
        if let Some((_, name)) = command[0].rsplit_once('/') {
            bail!(
                "{RULE_ID}: options.requireWrapper.except[{index}][0] `{}` is a path; use the basename `{name}`",
                command[0]
            );
        }
        except.push(CompiledPolicy {
            label: command.join(" "),
            command,
            ..CompiledPolicy::default()
        });
    }
    Ok(CompiledWrapper {
        command: entry.command,
        except,
        max_per_step: entry.max_per_step,
    })
}

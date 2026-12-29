use crate::generic::merge_generic_checks;
use crate::glob::build_globset;
use crate::types::{CheckCommand, CheckKind};
use anyhow::Result;
use globset::GlobSet;
use no_mistakes_rule_kernel::config::ci_checks::{CheckCommandDef, CheckFileArgs};
use std::collections::BTreeSet;

struct CompiledCommand<'a> {
    def: &'a CheckCommandDef,
    include: Option<GlobSet>,
    exclude: Option<GlobSet>,
    entrypoints: Option<GlobSet>,
}

/// Pre-compiled `checks.commands` glob matchers for repeated routing checks.
pub struct PreparedGenericChecks<'a> {
    commands: &'a [CheckCommandDef],
    compiled: Vec<CompiledCommand<'a>>,
}

impl<'a> PreparedGenericChecks<'a> {
    /// Compile all `include`, `exclude`, and `entrypoints` globs once.
    pub fn new(commands: &'a [CheckCommandDef]) -> Result<Self> {
        let mut compiled = Vec::with_capacity(commands.len());
        for def in commands {
            compiled.push(CompiledCommand {
                def,
                include: build_globset(&def.include)?,
                exclude: build_globset(&def.exclude)?,
                entrypoints: build_globset(&def.entrypoints)?,
            });
        }
        Ok(Self { commands, compiled })
    }

    /// Match `changed_files` against the compiled generic checks.
    pub fn match_files(
        &self,
        changed_files: &[String],
        missing: &BTreeSet<String>,
        skip_always: bool,
        matches_entrypoint: impl FnMut(&str, &GlobSet) -> Result<bool>,
    ) -> Result<Vec<CheckCommand>> {
        self.match_files_with_task_inputs(
            changed_files,
            missing,
            skip_always,
            matches_entrypoint,
            |_, _| Ok(false),
        )
    }

    /// Match `changed_files` against the compiled generic checks and opt-in task inputs.
    pub fn match_files_with_task_inputs(
        &self,
        changed_files: &[String],
        missing: &BTreeSet<String>,
        skip_always: bool,
        mut matches_entrypoint: impl FnMut(&str, &GlobSet) -> Result<bool>,
        mut matches_task_input: impl FnMut(usize, &str) -> Result<bool>,
    ) -> Result<Vec<CheckCommand>> {
        let mut out = Vec::new();
        for (index, entry) in self.compiled.iter().enumerate() {
            let def = entry.def;
            if skip_always && def.always {
                continue;
            }
            let matched = if def.always {
                changed_files.to_vec()
            } else {
                let mut matched = Vec::new();
                for file in changed_files {
                    if entry.exclude.as_ref().is_some_and(|set| set.is_match(file)) {
                        continue;
                    }
                    let included = entry.include.as_ref().is_some_and(|set| set.is_match(file));
                    let via_task_input = if included {
                        false
                    } else {
                        matches_task_input(index, file)?
                    };
                    let via_entrypoint = if included || via_task_input {
                        false
                    } else if let Some(set) = entry.entrypoints.as_ref() {
                        matches_entrypoint(file, set)?
                    } else {
                        false
                    };
                    if included || via_task_input || via_entrypoint {
                        matched.push(file.clone());
                    }
                }
                matched
            };
            if matched.is_empty() && !def.always {
                continue;
            }
            let mut command = def.command.clone();
            let files = if def.file_args == CheckFileArgs::Append {
                // Append only surviving files — a per-file command (e.g. eslint) on a
                // deleted path would fail. Whole-project checks still trigger below.
                let appended: Vec<String> = matched
                    .into_iter()
                    .filter(|file| !missing.contains(file))
                    .collect();
                if appended.is_empty() {
                    continue;
                }
                command.extend(appended.iter().cloned());
                appended
            } else {
                matched
            };
            out.push(CheckCommand {
                cwd: None,
                name: def.name.clone(),
                kind: CheckKind::Generic,
                command,
                files,
            });
        }
        Ok(out)
    }

    /// Match `changed_files` and apply `supersedes` and deduplication.
    pub fn evaluate_files(
        &self,
        changed_files: &[String],
        missing: &BTreeSet<String>,
        skip_always: bool,
        matches_entrypoint: impl FnMut(&str, &GlobSet) -> Result<bool>,
    ) -> Result<Vec<CheckCommand>> {
        let matched = self.match_files(changed_files, missing, skip_always, matches_entrypoint)?;
        Ok(merge_generic_checks(self.commands, Vec::new(), matched))
    }
}

//! Jest options that are written but that the parser of `tests plan jest` cannot read.

mod readers;

use super::{jest_projects, TestFilter};
use crate::codebase::check_facts::RunnerConfigFacts;
use crate::codebase::rules::RuleFinding;
use crate::config::v2::NoMistakesConfig;
use crate::integration_tests::types::JestMatchers;
use anyhow::Result;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct Unreadable {
    pub(super) findings: Vec<RuleFinding>,
    /// The tests that the configs in `findings` with setup files may name.
    pub(super) unjudged: Vec<Unjudged>,
}

pub(super) enum Unjudged {
    Anywhere,
    Folder(PathBuf),
    Named(TestFilter),
}

impl Unjudged {
    fn of(matchers: &JestMatchers) -> Result<Self> {
        let is_setup = |key: &str| key.starts_with("setupFiles");
        Ok(match &matchers.folder {
            _ if matchers.unread.iter().all(|unread| is_setup(unread.key)) => {
                Self::Named(jest_projects::filter(matchers)?)
            }
            Some(folder) => Self::Folder(folder.clone()),
            None => Self::Anywhere,
        })
    }

    pub(super) fn may_name(&self, file: &Path, rel: &str) -> bool {
        match self {
            Self::Anywhere => true,
            Self::Folder(folder) => file.starts_with(folder),
            Self::Named(filter) => filter.is_match(rel),
        }
    }
}

/// One finding for each Jest config that an entry reads and that does not parse or has an
/// unread matcher, `rootDir` or setup file, at the first of these. `check` runs each entry by itself
/// and merges equal findings, so one config has two only where entries lose different
/// things.
pub(super) fn find(
    root: &Path,
    config: &NoMistakesConfig,
    paths: &[&Path],
    visible_files: &crate::fx::PathSet,
    facts: &RunnerConfigFacts,
) -> Result<Unreadable> {
    let mut found = Unreadable::default();
    for path in paths {
        let Some(projects) = jest_projects::projects(path, facts) else {
            if let Some(lost) = readers::lost(root, config, None, true) {
                found.unjudged.push(Unjudged::Anywhere);
                found.findings.push(finding(root, path, ("config", 1), lost));
            }
            continue;
        };
        let mut unread = projects
            .iter()
            .flat_map(|project| {
                let matchers = jest_projects::matchers(project);
                matchers.unread.iter().map(move |unread| (matchers, unread))
            })
            .collect::<Vec<_>>();
        unread.sort_by_key(|(_, unread)| (unread.path.as_path() != *path, unread.line));
        let mut reported = false;
        for (matchers, unread) in unread {
            let folder = matchers.folder.as_deref();
            let has_setups = jest_projects::has_setups(matchers, visible_files);
            let Some(lost) = readers::lost(root, config, folder, has_setups) else {
                continue;
            };
            if has_setups {
                found.unjudged.push(Unjudged::of(matchers)?);
            }
            if !reported {
                let at = (unread.key, unread.line as usize);
                found.findings.push(finding(root, &unread.path, at, lost));
                reported = true;
            }
        }
    }
    Ok(found)
}

fn finding(root: &Path, file: &Path, at: (&str, usize), lost: &str) -> RuleFinding {
    let (key, line) = at;
    let rel = crate::codebase::ts_source::relative_slash_path(root, file);
    let (name, fix) = match key {
        "config" => ("config".to_string(), "correct its syntax"),
        "rootDir" => ("`rootDir`".to_string(), "write it as a literal string"),
        "setupFiles" | "setupFilesAfterEnv" => {
            (format!("`{key}`"), "write the files as a literal list in the config object")
        }
        _ => (format!("`{key}`"), "write the patterns as a literal list in the config object"),
    };
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: super::super::RULE_ID.to_string(),
        file: rel.clone(),
        line,
        message: format!("{rel}:{line}: Jest {name} is unanalyzable, so {lost}; {fix}"),
        import: None,
        target: Some(key.to_string()),
    }
}

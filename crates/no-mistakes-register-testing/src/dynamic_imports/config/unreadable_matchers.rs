//! Jest options that are written but that the parser of `tests plan jest` cannot read.

mod readers;

use super::unjudged::Unjudged;
use super::{jest_projects, ConfigSetupData};
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::RunnerConfigFacts;
use no_mistakes_core::codebase::rules::RuleFinding;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::{NoMistakesConfig, Unanalyzable};
use no_mistakes_core::integration_tests::types::UnreadJestReason;
use std::path::Path;

#[derive(Default)]
pub(super) struct Unreadable {
    pub(super) findings: Vec<RuleFinding>,
    /// The tests that the configs in `findings` with setup files may name.
    pub(super) unjudged: Vec<Unjudged>,
    /// The setup files for the tests of a config whose finding is ignored or suppressed.
    pub(super) setup_data: Vec<ConfigSetupData>,
}

/// One finding for each Jest config that an entry reads and that does not parse or has an
/// unread matcher, `rootDir` or setup file, at the first of these. `check` runs each entry by itself
/// and merges equal findings, so one config has two only where entries lose different
/// things.
pub(super) fn find(
    root: &Path,
    config: &NoMistakesConfig,
    paths: &[&Path],
    visible_files: &no_mistakes_core::fx::PathSet,
    facts: &RunnerConfigFacts,
    sources: &SourceStore,
) -> Result<Unreadable> {
    let mut found = Unreadable::default();
    let policy = super::super::with_facts::setup_low::policy(config)?.unanalyzable;
    let is_reported = |finding: &RuleFinding| {
        let mut kept = vec![finding.clone()];
        no_mistakes_core::codebase::rules::suppression::suppress_rule_findings_with_sources(
            root, &mut kept, sources,
        );
        policy != Unanalyzable::Ignore && !kept.is_empty()
    };
    for path in paths {
        let mut reported = None;
        let mut unjudged = Vec::new();
        if let Some(projects) = jest_projects::projects(path, facts) {
            let mut unread = projects
                .iter()
                .map(jest_projects::matchers)
                .flat_map(|matchers| matchers.unread.iter().map(move |unread| (matchers, unread)))
                .collect::<Vec<_>>();
            unread.sort_by_key(|(_, unread)| (unread.path.as_path() != *path, unread.line));
            for (matchers, unread) in unread {
                let folder = matchers.folder.as_deref();
                let has_setups = jest_projects::has_setups(matchers, visible_files);
                let Some(lost) = readers::lost(root, config, folder, has_setups) else {
                    continue;
                };
                unjudged.push((
                    Unjudged::of(matchers)?,
                    matchers.setup_files.clone(),
                    has_setups,
                ));
                let at = (unread.key, unread.line as usize);
                let why = &unread.reason;
                reported.get_or_insert_with(|| finding(root, &unread.path, at, lost, why));
            }
        } else if let Some(lost) = readers::lost(root, config, None, true) {
            unjudged.push((Unjudged::Anywhere, Vec::new(), true));
            let why = UnreadJestReason::Unreadable;
            reported = Some(finding(root, path, ("config", 1), lost, &why));
        }
        let Some(finding) = reported else {
            continue;
        };
        let keep_finding = is_reported(&finding);
        for (tests, setups, has_setups) in unjudged {
            if keep_finding {
                if has_setups {
                    found.unjudged.push(tests);
                }
            } else {
                let data = tests.judge(root, path, &setups, visible_files, sources)?;
                found.setup_data.extend(data);
            }
        }
        found.findings.push(finding);
    }
    Ok(found)
}

fn finding(
    root: &Path,
    file: &Path,
    at: (&str, usize),
    lost: &str,
    reason: &UnreadJestReason,
) -> RuleFinding {
    let (key, line) = at;
    let rel = no_mistakes_core::codebase::ts_source::relative_slash_path(root, file);
    let message = match (key, reason) {
        ("config", _) => format!("{rel}:{line}: Jest config is unanalyzable, so {lost}; correct its syntax"),
        ("rootDir", UnreadJestReason::Assigned) => format!(
            "{rel}:{line}: Jest `rootDir` is assigned after the config object is built, so {lost}; set `rootDir` as a literal string in the config object"
        ),
        ("rootDir", UnreadJestReason::MultipleFolders) => format!(
            "{rel}:{line}: Jest config names several `rootDir` folders in a partly read file, so {lost}; write the config as a plain object or separate project configs"
        ),
        ("rootDir", _) => format!("{rel}:{line}: Jest `rootDir` is unanalyzable, so {lost}; write it as a literal string"),
        (_, UnreadJestReason::UnsupportedPattern(pattern)) => format!(
            "{rel}:{line}: Jest `{key}` pattern `{pattern}` uses unsupported glob syntax, so {lost}; rewrite it in supported glob syntax"
        ),
        ("setupFiles" | "setupFilesAfterEnv", _) => format!(
            "{rel}:{line}: Jest `{key}` is unanalyzable, so {lost}; write the files as a literal list in the config object"
        ),
        _ => format!(
            "{rel}:{line}: Jest `{key}` is unanalyzable, so {lost}; write the patterns as a literal list in the config object"
        ),
    };
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: super::super::RULE_ID.to_string(),
        file: rel,
        line,
        message,
        import: None,
        target: Some(key.to_string()),
    }
}

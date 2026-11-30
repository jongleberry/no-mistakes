use super::{config, unproven, CheckFactMap, NoMistakesConfig, Options, SourceStore, RULE_ID};
use crate::codebase::rules::path_filter::filter_rule_files;
use crate::codebase::ts_source::relative_slash_path;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::FindingCause;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

pub(in crate::codebase::rules) fn prerequisite_status(
    root: &Path,
    settings: &NoMistakesConfig,
    files: &[PathBuf],
    id: &str,
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
) -> Result<BTreeMap<PathBuf, bool>> {
    let mut covered = BTreeMap::new();
    for app in settings.rule_applications(RULE_ID) {
        let options: Options = app.try_rule_options()?;
        let Some(required) = options
            .required_rules
            .iter()
            .find(|required| config::canonical_rule(required) == id)
        else {
            continue;
        };
        let selected = filter_rule_files(root, settings, app, files)?;
        if selected.is_empty() {
            continue;
        }
        let config = config::load(root, &options, sources);
        for path in selected {
            let proven = config.as_ref().is_ok_and(|config| {
                unproven(
                    config,
                    &relative_slash_path(root, &path),
                    required,
                    &path,
                    facts,
                )
                .is_none()
            });
            covered
                .entry(path)
                .and_modify(|was_proven| *was_proven |= proven)
                .or_insert(proven);
        }
    }
    Ok(covered)
}

pub(super) fn causes(
    id: &str,
    path: &Path,
    file: &str,
    dependent: &BTreeMap<PathBuf, usize>,
) -> Vec<FindingCause> {
    let Some(&line) = dependent
        .get(path)
        .filter(|_| config::canonical_rule(id) == "no-var")
    else {
        return Vec::new();
    };
    vec![FindingCause {
        kind: "lint-prerequisite",
        file: file.into(),
        line: Some(line),
        callee: Some(crate::codebase::rules::vitest_default_excludes::RULE_ID.into()),
        detail: "The Vitest exclude spread is unanalyzable without the no-var prerequisite.".into(),
    }]
}

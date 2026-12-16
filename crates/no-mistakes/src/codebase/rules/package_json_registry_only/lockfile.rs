use super::{relative_slash_path, ClassifiedFinding, Options, Path, RuleFinding, RULE_ID};
pub(super) fn check(
    root: &Path,
    lockfile_root: &Path,
    opts: &Options,
    sources: &crate::codebase::ts_source::SourceStore,
) -> Vec<ClassifiedFinding> {
    let Some(lockfile_path) = &opts.lockfile else {
        return Vec::new();
    };
    let lockfile_abs = lockfile_root.join(lockfile_path);
    let content = match sources.read_path(&lockfile_abs) {
        Ok(content) => content,
        Err(error) => {
            return vec![super::super::manifest_analysis::unavailable(
                root,
                &lockfile_abs,
                RULE_ID,
                error,
            )]
        }
    };
    let file = relative_slash_path(root, &lockfile_abs);
    let docs = match crate::codebase::lockfile::pnpm::load_documents(&content) {
        Ok(docs) => docs,
        Err(error) => {
            return vec![parse_finding(
                &file,
                &format!("could not be parsed: {error:?}"),
            )]
        }
    };
    if crate::codebase::lockfile::pnpm::validate_env_prefix(&docs).is_err() {
        return vec![parse_finding(
            &file,
            "has a non-env document before the project lockfile",
        )];
    }
    let mut pairs: Vec<(&serde_yaml::Value, &serde_yaml::Value)> = Vec::new();
    for packages in crate::codebase::lockfile::pnpm::package_maps(&docs) {
        pairs.extend(packages.iter());
    }
    no_mistakes_rules_quality::package_json_registry_only::check_resolutions(file, pairs)
        .into_iter()
        .map(ClassifiedFinding::Definite)
        .collect()
}

fn parse_finding(file: &str, detail: &str) -> ClassifiedFinding {
    ClassifiedFinding::Unanalyzable(RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line: 1,
        message: format!("{file}: pnpm lockfile {detail}"),
        import: None,
        target: Some("unanalyzable".to_owned()),
    })
}

use super::{
    ClassifiedFinding, IntoParallelRefIterator, Options, ParallelIterator, Path, PathBuf,
    PreparedOptions, RULE_ID,
};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_rule_kernel::source_access::RuleSources;

pub(super) fn scan(
    root: &Path,
    opts: &Options,
    files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
) -> anyhow::Result<Vec<ClassifiedFinding>> {
    let prepared = opts.prepare()?;
    let mut findings: Vec<ClassifiedFinding> = files
        .par_iter()
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name == "package.json")
                && !relative_slash_path(root, path)
                    .split('/')
                    .any(|component| component == "node_modules")
                && !prepared
                    .exclude_paths
                    .is_match(&relative_slash_path(root, path))
        })
        .flat_map(|path| check_package_json_with_sources(path, root, sources, &prepared))
        .collect();
    findings.sort_by(|a, b| {
        a.finding()
            .file
            .cmp(&b.finding().file)
            .then(a.finding().message.cmp(&b.finding().message))
    });
    Ok(findings)
}

pub(crate) fn check_package_json_with_sources(
    path: &Path,
    root: &Path,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    prepared: &PreparedOptions,
) -> Vec<ClassifiedFinding> {
    let json = match sources.parse_json_path(path) {
        Ok(json) => json,
        Err(error) => {
            return vec![
                no_mistakes_core::codebase::rules::manifest_analysis::unavailable(
                    root, path, RULE_ID, error,
                ),
            ]
        }
    };
    let relative = relative_slash_path(root, path);
    let allowed = prepared.allowed_packages.get(&relative);
    no_mistakes_rules_quality::package_json_no_exact_versions::check_package_json_value(
        path,
        root,
        &json,
        &|key| sources.key_line(path, key),
        &|name| allowed.is_some_and(|names| names.contains(name)),
    )
    .into_iter()
    .map(ClassifiedFinding::Definite)
    .collect()
}

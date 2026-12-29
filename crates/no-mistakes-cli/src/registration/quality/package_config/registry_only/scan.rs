use super::{
    lockfile, ClassifiedFinding, IntoParallelRefIterator, Options, ParallelIterator, Path, PathBuf,
    RULE_ID,
};

use no_mistakes_rule_kernel::source_access::RuleSources;

pub(super) fn scan(
    root: &Path,
    opts: &Options,
    files: &[PathBuf],
    target_roots: &[PathBuf],
    rule_filter: &no_mistakes_core::codebase::rules::path_filter::RulePathFilter,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
) -> Vec<ClassifiedFinding> {
    let mut findings: Vec<ClassifiedFinding> = files
        .par_iter()
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n == "package.json")
                && !p.components().any(|c| c.as_os_str() == "node_modules")
                && (opts.scopes.is_empty()
                    || opts.scopes.iter().any(|s| {
                        p.starts_with(if s.is_absolute() {
                            s.clone()
                        } else {
                            no_mistakes_core::config::resolve(root, s)
                        })
                    }))
        })
        .flat_map(|path| check_package_json_with_sources(path, root, sources))
        .collect();
    findings.extend(
        target_roots
            .par_iter()
            .flat_map(|lockfile_root| {
                let Some(lockfile_path) = &opts.lockfile else {
                    return Vec::new();
                };
                if !rule_filter.is_match(&lockfile_root.join(lockfile_path)) {
                    return Vec::new();
                }
                lockfile::check(root, lockfile_root, opts, sources)
            })
            .collect::<Vec<_>>(),
    );
    findings.sort_by(|a, b| {
        a.finding()
            .file
            .cmp(&b.finding().file)
            .then(a.finding().message.cmp(&b.finding().message))
    });
    findings
}

pub(crate) fn check_package_json_with_sources(
    path: &Path,
    root: &Path,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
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
    no_mistakes_rules_quality::package_json_registry_only::check_package_json_value(
        path,
        root,
        &json,
        &|key| sources.key_line(path, key),
    )
    .into_iter()
    .map(ClassifiedFinding::Definite)
    .collect()
}

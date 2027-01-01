use super::{
    included, ClassifiedFinding, IntoParallelRefIterator, ParallelIterator, Path, PathBuf, RULE_ID,
};
use no_mistakes_rules_quality::pnpm_overrides_ban as policy;

pub(super) fn scan(
    root: &Path,
    files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
) -> Vec<ClassifiedFinding> {
    let mut findings: Vec<ClassifiedFinding> = files
        .par_iter()
        .flat_map(
            |path| match path.file_name().and_then(|name| name.to_str()) {
                Some("pnpm-workspace.yaml") => check_workspace(root, path, files, sources),
                Some("package.json") => check_package_json(root, path, sources),
                _ => Vec::new(),
            },
        )
        .collect();
    // A selected included override file stays in scope when the root workspace
    // file itself is filtered out.
    let root_yaml = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &no_mistakes_core::config::resolve(root, Path::new("pnpm-workspace.yaml")),
    );
    let root_selected = files.iter().any(|candidate| {
        no_mistakes_core::codebase::ts_resolver::normalize_path(candidate) == root_yaml
    });
    let has_yaml = files.iter().any(|path| {
        path.extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| matches!(ext, "yaml" | "yml"))
    });
    if !root_selected && has_yaml {
        match sources.read_path(&root_yaml) {
            Ok(source) => findings.extend(included::included_override_findings(
                root, &root_yaml, &source, sources, files,
            )),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => findings.push(
                no_mistakes_core::codebase::rules::manifest_analysis::unavailable(
                    root, &root_yaml, RULE_ID, error,
                ),
            ),
        }
    }
    findings
}

fn check_workspace(
    root: &Path,
    path: &Path,
    files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
) -> Vec<ClassifiedFinding> {
    let source = match sources.read_path(path) {
        Ok(source) => source,
        Err(error) => {
            return vec![
                no_mistakes_core::codebase::rules::manifest_analysis::unavailable(
                    root, path, RULE_ID, error,
                ),
            ]
        }
    };
    match serde_yaml::from_str::<serde_yaml::Value>(&source) {
        Ok(value) => {
            let mut findings = Vec::new();
            if let Some(item) = policy::workspace(root, path, &source, &value) {
                findings.push(ClassifiedFinding::Definite(item));
            }
            findings.extend(included::included_override_findings(
                root, path, &source, sources, files,
            ));
            findings
        }
        Err(error) => vec![
            no_mistakes_core::codebase::rules::manifest_analysis::unavailable(
                root,
                path,
                RULE_ID,
                format!("failed to parse YAML: {error}"),
            ),
        ],
    }
}

fn check_package_json(
    root: &Path,
    path: &Path,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
) -> Vec<ClassifiedFinding> {
    let source = match sources.read_path(path) {
        Ok(source) => source,
        Err(error) => {
            return vec![
                no_mistakes_core::codebase::rules::manifest_analysis::unavailable(
                    root, path, RULE_ID, error,
                ),
            ]
        }
    };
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
    policy::package(root, path, &source, &json)
        .into_iter()
        .map(ClassifiedFinding::Definite)
        .collect()
}

use super::{relative_slash_path, ClassifiedFinding, Options, Path, RuleFinding, RULE_ID};
use globset::{Glob, GlobSetBuilder};
use no_mistakes_core::codebase::lockfile::policy::{
    check_bun_registry_resolutions, check_npm_registry_resolutions,
    check_yarn_registry_resolutions, is_registry_tarball_url, resolve_js_lockfile_format,
    FormatResolutionError, JsLockfileFormat, NonRegistryResolution,
};

pub(super) fn check(
    root: &Path,
    lockfile_root: &Path,
    opts: &Options,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
) -> Vec<ClassifiedFinding> {
    let Some(lockfile_path) = &opts.lockfile else {
        return Vec::new();
    };
    let lockfile_abs = lockfile_root.join(lockfile_path);
    let content = match sources.read_path(&lockfile_abs) {
        Ok(content) => content,
        Err(error) => {
            return vec![
                no_mistakes_core::codebase::rules::manifest_analysis::unavailable(
                    root,
                    &lockfile_abs,
                    RULE_ID,
                    error,
                ),
            ]
        }
    };
    let file = relative_slash_path(root, &lockfile_abs);
    let basename = lockfile_abs.file_name().and_then(|name| name.to_str());
    let format = match resolve_js_lockfile_format(basename, opts.lockfile_format) {
        Ok(format) => format,
        Err(FormatResolutionError::BinaryBunLock) => {
            return vec![format_finding(
                &file,
                "bun lockfile",
                "is a binary bun.lockb file that cannot be parsed; migrate to text bun.lock",
            )];
        }
        Err(FormatResolutionError::Unsupported(name)) => {
            return vec![format_finding(
                &file,
                "lockfile",
                &format!(
                    "has unsupported lockfile format `{name}`; supported basenames are pnpm-lock.yaml, package-lock.json, npm-shrinkwrap.json, yarn.lock, and bun.lock (or set options.lockfileFormat)"
                ),
            )];
        }
    };
    match format {
        JsLockfileFormat::Pnpm => check_pnpm(file, &content),
        JsLockfileFormat::Npm => check_npm(file, &lockfile_abs, &content, sources),
        JsLockfileFormat::Yarn => check_resolutions_result(
            file,
            "yarn lockfile",
            check_yarn_registry_resolutions(&content),
        ),
        JsLockfileFormat::Bun => check_resolutions_result(
            file,
            "bun lockfile",
            check_bun_registry_resolutions(&content),
        ),
    }
}

fn check_pnpm(file: String, content: &str) -> Vec<ClassifiedFinding> {
    let docs = match no_mistakes_core::codebase::lockfile::pnpm::load_documents(content) {
        Ok(docs) => docs,
        Err(error) => {
            return vec![format_finding(
                &file,
                "pnpm lockfile",
                &format!("could not be parsed: {error:?}"),
            )]
        }
    };
    if no_mistakes_core::codebase::lockfile::pnpm::validate_env_prefix(&docs).is_err() {
        return vec![format_finding(
            &file,
            "pnpm lockfile",
            "has a non-env document before the project lockfile",
        )];
    }
    let mut pairs: Vec<(&serde_yaml::Value, &serde_yaml::Value)> = Vec::new();
    for packages in no_mistakes_core::codebase::lockfile::pnpm::package_maps(&docs) {
        pairs.extend(packages.iter());
    }
    no_mistakes_rules_quality::package_json_registry_only::check_resolutions(
        file,
        pairs,
        is_registry_tarball_url,
    )
    .into_iter()
    .map(ClassifiedFinding::Definite)
    .collect()
}

fn check_npm(
    file: String,
    lockfile_abs: &Path,
    content: &str,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
) -> Vec<ClassifiedFinding> {
    let fallback_globs = lockfile_abs
        .parent()
        .and_then(|dir| sources.parse_json_path(&dir.join("package.json")).ok())
        .map(|json| manifest_workspace_globs(&json))
        .unwrap_or_default();
    let result = check_npm_registry_resolutions(content, &fallback_globs, |globs| {
        let mut builder = GlobSetBuilder::new();
        for pattern in globs {
            if let Ok(glob) = Glob::new(pattern) {
                builder.add(glob);
            }
        }
        let set = builder.build().ok();
        move |candidate: &str| {
            set.as_ref()
                .is_some_and(|matcher| matcher.is_match(candidate))
        }
    });
    check_resolutions_result(file, "npm lockfile", result)
}

fn manifest_workspace_globs(json: &serde_json::Value) -> Vec<String> {
    let Some(ws) = json.get("workspaces") else {
        return Vec::new();
    };
    let Some(list) = ws
        .as_array()
        .or_else(|| ws.get("packages").and_then(serde_json::Value::as_array))
    else {
        return Vec::new();
    };
    list.iter()
        .filter_map(serde_json::Value::as_str)
        .map(|s| s.trim_start_matches("./").trim_end_matches('/').to_owned())
        .filter(|s| !s.is_empty())
        .collect()
}

fn check_resolutions_result(
    file: String,
    label: &str,
    result: Result<Vec<NonRegistryResolution>, String>,
) -> Vec<ClassifiedFinding> {
    match result {
        Ok(items) => {
            let entries = items
                .into_iter()
                .map(|item| (item.package, item.reason))
                .collect();
            no_mistakes_rules_quality::package_json_registry_only::check_non_registry_entries(
                file, entries,
            )
            .into_iter()
            .map(ClassifiedFinding::Definite)
            .collect()
        }
        Err(detail) => vec![format_finding(&file, label, &detail)],
    }
}

fn format_finding(file: &str, label: &str, detail: &str) -> ClassifiedFinding {
    ClassifiedFinding::Unanalyzable(RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line: 1,
        message: format!("{file}: {label} {detail}"),
        import: None,
        target: Some("unanalyzable".to_owned()),
    })
}

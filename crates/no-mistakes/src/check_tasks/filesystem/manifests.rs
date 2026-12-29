use super::{rules, NoMistakesConfig, Path, PathBuf, Result};
use no_mistakes::codebase::rules::analysis_policy::AnalysisDiagnostics;
use std::borrow::Cow;

pub(super) fn run<'a>(
    root: &Path,
    config: &'a NoMistakesConfig,
    files: &[PathBuf],
    prepared: &rules::filesystem_dispatch::PreparedFilesystemRuleInputs<'_>,
    defer_suppression: bool,
) -> Result<(Cow<'a, NoMistakesConfig>, AnalysisDiagnostics)> {
    let managed = [
        rules::DEPENDENCY_LICENSE_POLICY,
        rules::PACKAGE_JSON_REQUIRED_FIELDS,
        rules::PACKAGE_JSON_WORKSPACE_COVERAGE,
        rules::PACKAGE_JSON_NO_EXACT_VERSIONS,
        rules::PACKAGE_JSON_REGISTRY_ONLY,
        rules::PNPM_OVERRIDES_BAN,
        rules::PNPM_RELEASE_AGE_POLICY,
        rules::TSCONFIG_ALIAS_FOLDER_MAPPING,
    ];
    if !managed.iter().any(|rule| rules::rule_enabled(config, rule)) {
        return Ok((Cow::Borrowed(config), AnalysisDiagnostics::default()));
    }
    let mut remaining = config.clone();
    let mut diagnostics = AnalysisDiagnostics::default();
    macro_rules! collect {
        ($module:ident) => {
            if rules::rule_enabled(config, rules::$module::RULE_ID) {
                let id = rules::$module::RULE_ID;
                let result = no_mistakes::perf_trace::filesystem_rule(id, || {
                    rules::$module::diagnostics_with_files_and_sources(
                        root,
                        config,
                        files,
                        &prepared.sources,
                        defer_suppression,
                    )
                });
                // A failure here must not drop the results of the other rules.
                let rule_diagnostics = match prepared.session {
                    Some(session) => session
                        .capture_check_result(id, result)?
                        .unwrap_or_default(),
                    None => result?,
                };
                diagnostics.append(rule_diagnostics);
                super::handled::mark(&mut remaining, |rule| rule == id);
            }
        };
    }
    collect!(dependency_license_policy);
    collect!(package_json_required_fields);
    collect!(package_json_workspace_coverage);
    collect!(package_json_no_exact_versions);
    collect!(package_json_registry_only);
    collect!(pnpm_overrides_ban);
    collect!(pnpm_release_age_policy);
    collect!(tsconfig_alias_folder_mapping);
    Ok((Cow::Owned(remaining), diagnostics))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

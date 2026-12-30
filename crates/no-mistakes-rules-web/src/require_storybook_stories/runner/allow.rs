use super::{NoMistakesConfig, Options, Path};
use no_mistakes_core::codebase::rules::{
    allow_audit::{is_literal_file, missing_file_findings_with_inferred},
    config_diagnostic, RuleFinding,
};
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::schema::RuleDef;
use no_mistakes_rule_kernel::config_entries::ConfigEntries;

/// The config lines of the opt-outs, which also accept their snake_case option names.
pub(super) fn config_entries(
    root: &Path,
    config: &NoMistakesConfig,
    sources: &SourceStore,
    rule: &RuleDef,
) -> ConfigEntries {
    let entries = config_diagnostic::config_entries(root, config, sources, rule);
    let snake_case = [
        ("allowFiles", "allow_files"),
        ("allowComponents", "allow_components"),
    ]
    .map(|(option, alias)| (option, alias, rule.options.get(option).is_none()));
    ConfigEntries::new(move |option, entry| {
        let authored = snake_case
            .iter()
            .find(|(name, _, aliased)| *aliased && *name == option)
            .map_or(option, |(_, alias, _)| *alias);
        entries.location(authored, entry)
    })
}

pub(super) fn missing_findings(
    root: &Path,
    project_root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    sources: &SourceStore,
    opts: &Options,
    selection: (
        &super::GlobMatcher,
        &super::GlobMatcher,
        &no_mistakes_core::codebase::config::InferredRoots,
    ),
) -> Vec<RuleFinding> {
    let (include, exclude, inferred) = selection;
    let mut findings = Vec::new();
    for (option, alias, entries, component) in [
        ("allowFiles", "allow_files", &opts.allow_files, false),
        (
            "allowComponents",
            "allow_components",
            &opts.allow_components,
            true,
        ),
    ] {
        let option = if rule.options.get(option).is_some() {
            option
        } else {
            alias
        };
        findings.extend(missing_file_findings_with_inferred(
            root,
            config,
            rule,
            sources,
            option,
            entries.keys().map(|key| {
                let file = if component {
                    key.rsplit_once('#').map_or(key.as_str(), |(file, _)| file)
                } else {
                    key.as_str()
                };
                let path = no_mistakes_core::codebase::ts_resolver::normalize_path(
                    &no_mistakes_core::config::resolve(project_root, Path::new(file)),
                );
                let relative = relative_slash_path(project_root, &path);
                (
                    if is_literal_file(file)
                        && (opts.include.is_empty() || include.is_match(&relative))
                        && !exclude.is_match(&relative)
                    {
                        relative_slash_path(root, &path)
                    } else {
                        String::new()
                    },
                    key.clone(),
                )
            }),
            Some(inferred),
        ));
    }
    findings
}

use super::{patterns, NoMistakesConfig, Path, PathBuf, Result, RuleDef};
use crate::codebase::{
    config::InferredRoots,
    postgres,
    rules::{
        self, complexity, crap, duplication, forbidden_lint_suppressions as lint,
        path_filter::RulePathFilter, test_no_duplicate_bodies as bodies, test_no_skips,
        RuleGlobFilter,
    },
    ts_source::{relative_slash_path, VisiblePathSnapshot},
};

/// A supplied subset cannot prove the absence of a supported source.
pub(crate) fn source_warnings(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    snapshot: &VisiblePathSnapshot,
    selection: &bodies::TestBodySelection,
    inferred: &mut InferredRoots,
) -> Result<Vec<String>> {
    let mut warnings = Vec::new();
    if !snapshot.has_complete_request_inventory() {
        return Ok(warnings);
    }
    warnings.extend(rules::no_mistakes_config::paths::runner_warnings(
        root, config, files,
    )?);
    for rule in &config.rules {
        if !rule.enabled || !config.rule_has_effective_target(rule) {
            continue;
        }
        if matches!(
            rule.rule.as_str(),
            "integration-test-no-mocks" | "test-no-unmocked-dynamic-imports"
        ) {
            project_warnings(root, config, rule, files, &mut warnings)?;
        }
        let Some(selector) = selector(rule)? else {
            continue;
        };
        if !selector.has_input(root, config, rule, files, selection, inferred)? {
            let name = rule.name.as_deref().unwrap_or(&rule.rule);
            warnings.push(format!(
                "{name}: {} {:?} matches no supported source files. Check the paths and the languages supported by {}.",
                selector.field, selector.globs, rule.rule
            ));
        }
    }
    Ok(warnings)
}

struct Selector<'a> {
    field: &'static str,
    globs: std::borrow::Cow<'a, [String]>,
}

fn selector(rule: &RuleDef) -> Result<Option<Selector<'_>>> {
    let id = rule.rule.as_str();
    let field = match id {
        lint::RULE_ID => "files",
        id if postgres::PREPARED_EMBEDDED_SQL_RULE_IDS.contains(&id) => "include",
        complexity::RULE_ID
        | crap::RULE_ID
        | duplication::RULE_ID
        | test_no_skips::RULE_ID
        | bodies::RULE_ID => "",
        _ => return Ok(None),
    };
    if !field.is_empty() {
        if let Some(globs) = patterns(rule, field)?.filter(|patterns| !patterns.is_empty()) {
            return Ok(Some(Selector {
                field: if field == "files" {
                    "options.files"
                } else {
                    "options.include"
                },
                globs: std::borrow::Cow::Owned(globs),
            }));
        }
    }
    Ok((!rule.include.is_empty()).then_some(Selector {
        field: "include",
        globs: std::borrow::Cow::Borrowed(&rule.include),
    }))
}

impl Selector<'_> {
    fn has_input(
        &self,
        root: &Path,
        config: &NoMistakesConfig,
        rule: &RuleDef,
        files: &[PathBuf],
        selection: &bodies::TestBodySelection,
        inferred: &mut InferredRoots,
    ) -> Result<bool> {
        if rule.rule == lint::RULE_ID {
            let options = rule.try_rule_options()?;
            return Ok(!lint::application_files_with_inferred(
                root, config, rule, &options, files, inferred,
            )?
            .is_empty());
        }
        let filter = RulePathFilter::new_with_inferred(root, config, rule, inferred)?;
        let id = rule.rule.as_str();
        // Native skip checks and filesystem SQL scans narrow discovery to
        // their roots and skipped directories. Graph rules use the path filter.
        let scoped = id == test_no_skips::RULE_ID
            || (postgres::PREPARED_EMBEDDED_SQL_RULE_IDS.contains(&id)
                && !matches!(
                    id,
                    "postgres-no-mutable-sql-registry" | "postgres-no-unbounded-sql-identifier"
                ));
        let scope = scoped.then(|| {
            (
                rules::target_roots_with_inferred(root, config, rule, inferred),
                rules::skip_dir_set(config),
            )
        });
        let admitted = |path: &Path| {
            filter.is_match(path)
                && scope.as_ref().is_none_or(|(roots, skip)| {
                    rules::file_allowed_by_roots_and_skip(root, skip, path, roots)
                })
        };
        let any =
            |supports: fn(&Path) -> bool| files.iter().any(|path| supports(path) && admitted(path));
        match id {
            complexity::RULE_ID => {
                let targets = rules::target_roots_with_inferred(root, config, rule, inferred);
                let skipped = crate::codebase::ts_source::RuleSkipEntries::new(
                    root,
                    &rule.include,
                    &targets,
                    &config.filesystem.skip_directories,
                    files,
                );
                Ok(files.iter().any(|path| {
                    complexity::is_supported_source(path) && admitted(path) && !skipped.skips(path)
                }))
            }
            crap::RULE_ID => Ok(any(complexity::is_supported_source)),
            duplication::RULE_ID => Ok(any(|path| {
                duplication::DuplicationLanguage::from_path(path).is_some()
            })),
            test_no_skips::RULE_ID => Ok(any(test_no_skips::is_native_source)),
            // The prepared selection can also contain explicitly named nested tests.
            bodies::RULE_ID => Ok(selection
                .paths_for(rule)
                .is_some_and(|paths| !paths.is_empty())),
            _ => {
                let includes = if self.field == "options.include" {
                    self.globs.as_ref()
                } else {
                    &[]
                };
                let excludes = patterns(rule, "exclude")?.unwrap_or_default();
                let options = RuleGlobFilter::new(id, includes, &excludes)?;
                let supports = postgres::source_matcher(config, rule)?;
                Ok(files.iter().filter(|path| admitted(path)).any(|path| {
                    let relative = relative_slash_path(root, path);
                    options.includes(&relative) && supports(path, &relative)
                }))
            }
        }
    }
}

fn project_warnings(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    files: &[PathBuf],
    warnings: &mut Vec<String>,
) -> Result<()> {
    for (runner, names, policies) in [
        ("bun", &rule.tests.bun, &config.tests.bun.projects),
        ("vitest", &rule.tests.vitest, &config.tests.vitest.projects),
    ] {
        for name in names {
            let Some(project) = policies.get(name).and_then(|policy| {
                crate::integration_tests::config::configured_project(root, name, policy)
            }) else {
                continue;
            };
            let filter = crate::codebase::test_discovery::compile_project_filter(&project)?;
            if !files
                .iter()
                .any(|file| filter.is_match(&relative_slash_path(root, file)))
            {
                let id = rule.name.as_deref().unwrap_or(&rule.rule);
                warnings.push(format!(
                    "{id}: tests.{runner} project {name} matches no files. Check tests.{runner}.projects.{name}.include and exclude."
                ));
            }
        }
    }
    Ok(())
}

use super::{patterns, NoMistakesConfig, Path, PathBuf, Result, RuleDef};
use crate::codebase::{
    config::InferredRoots,
    postgres,
    rules::{
        complexity, crap, duplication, forbidden_lint_suppressions as lint,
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
    for rule in &config.rules {
        if !rule.enabled || !config.rule_has_effective_target(rule) {
            continue;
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
            return Ok(!lint::selection::application_files(
                root, config, rule, &options, files, inferred,
            )?
            .is_empty());
        }
        let filter = RulePathFilter::new_with_inferred(root, config, rule, inferred)?;
        let any = |supports: fn(&Path) -> bool| {
            files
                .iter()
                .any(|path| supports(path) && filter.is_match(path))
        };
        let id = rule.rule.as_str();
        match id {
            complexity::RULE_ID | crap::RULE_ID => Ok(any(complexity::is_supported_source)),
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
                Ok(files
                    .iter()
                    .filter(|path| filter.is_match(path))
                    .any(|path| {
                        let relative = relative_slash_path(root, path);
                        options.includes(&relative) && supports(path, &relative)
                    }))
            }
        }
    }
}

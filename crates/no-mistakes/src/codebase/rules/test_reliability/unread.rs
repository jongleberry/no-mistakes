use super::{options, scope::ConfigPaths, Allowlist, Location, RetryOptions, Shape, SourceDemand};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::rules::{path_filter::GlobMatcher, selected_rule_files_with_sources};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig, Unanalyzable};
use anyhow::Result;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_testing::test_reliability::{finding_details, Position, SettingsImport};
use std::path::{Path, PathBuf};

/// Judges the parts of a runner config that its file does not show.
#[derive(Clone, Copy)]
pub(super) struct Unread<'a> {
    pub(super) root: &'a Path,
    pub(super) rule: &'a RuleDef,
    pub(super) files: &'a [PathBuf],
    pub(super) paths: &'a ConfigPaths,
    pub(super) factory_files: &'a GlobMatcher,
    pub(super) facts: Option<&'a CheckFactMap>,
    pub(super) policy: Unanalyzable,
}

impl Unread<'_> {
    pub(super) fn fails(&self) -> bool {
        matches!(self.policy, Unanalyzable::Report | Unanalyzable::Error)
    }

    /// Whether this rule judges the value in the module that it comes from: the
    /// config that another config file exports, or what a factory returns.
    pub(super) fn judged_elsewhere(&self, location: &Location) -> bool {
        let Some(settings) = &location.settings_import else {
            return false;
        };
        let demand = settings.module.as_ref().and_then(|module| {
            let judged = self.files.contains(module);
            judged.then(|| {
                self.paths
                    .source(self.root, module, self.rule, self.factory_files)
            })?
        });
        demand.is_some_and(|demand| self.judges(demand, settings, location.shape))
    }

    fn judges(&self, demand: SourceDemand, settings: &SettingsImport, shape: Shape) -> bool {
        let Shape::UnreadRetry(target, position) = shape else {
            return false;
        };
        let vitest = target == "Vitest test.retry";
        let config = if vitest {
            demand.vitest_config
        } else {
            demand.playwright_config
        };
        if config && settings.import.name.as_ref() == "default" {
            // The source run reads the export as a whole config, or as Vitest's
            // list of projects. So it judges `base`, but not `base.ci`, and not
            // a `retry` of `base` that is used as the `test` block.
            let members: Vec<_> = settings.members.iter().map(String::as_str).collect();
            return match (position, members.as_slice()) {
                (Position::Config | Position::Project, []) => true,
                (Position::Projects, [] | ["test", "projects"]) => vitest,
                (Position::Test, ["test"]) => vitest,
                (Position::Projects, ["projects"]) => !vitest,
                _ => false,
            };
        }
        let module = settings.module.as_ref();
        let facts = module.and_then(|module| self.facts?.ts.get(module));
        !vitest
            && demand.playwright_factory
            && settings.called
            && matches!(position, Position::Config | Position::Project)
            && facts.is_some_and(|facts| {
                let mut locations = facts.test_reliability.iter();
                locations.any(|known| known.factory.as_ref() == Some(&settings.import.name))
            })
    }

    pub(super) fn finding(
        &self,
        file: &str,
        location: &Location,
        max_retries: u64,
    ) -> Option<RuleFinding> {
        let (target, message) = finding_details(location, &self.rule.rule, max_retries)?;
        Some(RuleFinding {
            rule: self.rule.rule.clone(),
            file: file.into(),
            line: location.line,
            message,
            import: None,
            target: Some(target.into()),
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        })
    }
}

/// The unread parts that `unanalyzable: advise` reports without failing. The
/// dispatcher of the file rules returns only findings.
#[doc(hidden)]
pub fn advisories(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    facts: &CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    let mut advisories = Vec::new();
    for rule in config.rule_applications(super::TEST_NO_RETRIES) {
        let policy = config.effective_rule_analysis(rule)?.unanalyzable;
        if policy != Unanalyzable::Advise {
            continue;
        }
        let options: RetryOptions = rule.try_rule_options()?;
        let factory_files = options.factory_files()?;
        let allowlist = Allowlist::compile(&rule.rule, options.allowlist)?;
        let paths = ConfigPaths::new(root, config)?;
        let files = selected_rule_files_with_sources(root, config, rule, files, sources)?;
        let unread = Unread {
            root,
            rule,
            files: &files,
            paths: &paths,
            factory_files: &factory_files,
            facts: Some(facts),
            policy,
        };
        for path in &files {
            let relative = relative_slash_path(root, path);
            let locations = facts.ts.get(path).into_iter();
            for location in locations.flat_map(|facts| &facts.test_reliability) {
                let project = location.project.as_deref();
                let mut selectors = allowlist.selectors.iter();
                if matches!(location.shape, Shape::UnreadRetry(..))
                    && !unread.judged_elsewhere(location)
                {
                    if let Some(entries) = super::imported_projects::resolved(location) {
                        advisories.extend(super::imported_projects::advisories(
                            root,
                            &relative,
                            entries,
                            &allowlist,
                            &unread,
                            options.max_retries,
                            rule.message.as_deref(),
                        ));
                    } else if !selectors
                        .any(|entry: &options::Selector| entry.matches(&relative, project))
                    {
                        let mut finding = unread.finding(&relative, location, options.max_retries);
                        if let Some((finding, message)) = finding.as_mut().zip(rule.message.as_ref())
                        {
                            finding.message =
                                with_message(Some(message), std::mem::take(&mut finding.message));
                        }
                        advisories.extend(finding);
                    }
                }
            }
        }
    }
    advisories.sort();
    advisories.dedup();
    Ok(advisories)
}

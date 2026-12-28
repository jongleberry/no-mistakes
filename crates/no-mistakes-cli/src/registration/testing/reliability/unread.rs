use super::{scope::ConfigPaths, Inputs, Location, Shape, SourceDemand};
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::check_outcome::CheckInputFailure;
use no_mistakes_core::codebase::ts_source::has_disable_file_comment;
use no_mistakes_core::config::v2::{schema::RuleDef, Unanalyzable};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::path_filter::GlobMatcher;
use no_mistakes_rule_kernel::source_access::reread_source;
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

pub(super) fn unreadable(
    inputs: &Inputs<'_>,
    path: &Path,
    relative: &str,
    id: &str,
    message: String,
) -> Result<Vec<RuleFinding>> {
    let goal = format!("{id} can verify its test settings");
    let message = no_mistakes_rule_kernel::syntax::unparsed_file_message(&message, &goal);
    if reread_source(inputs.sources, path)
        .is_some_and(|source| has_disable_file_comment(&source, id))
    {
        return Ok(vec![RuleFinding {
            rule: id.into(),
            file: relative.into(),
            line: 1,
            message,
            import: None,
            target: Some("unanalyzable".into()),
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        }]);
    }
    Err(CheckInputFailure {
        file: Some(PathBuf::from(relative)),
        property: None,
        message,
    }
    .into())
}

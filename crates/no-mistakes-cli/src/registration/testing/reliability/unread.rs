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

impl<'a> Unread<'a> {
    /// Whether a separate runner config already covers this imported value.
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
        demand.is_some_and(|demand| Self::judges(demand, settings, location.shape))
    }

    fn judges(demand: SourceDemand, settings: &SettingsImport, shape: Shape) -> bool {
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
        false
    }

    /// A resolved identity already proves what the caller passes through.
    /// Otherwise use only the matching export, never every helper in the file.
    pub(super) fn listed(
        &self,
        location: &Location,
    ) -> Option<(&'a Path, impl Iterator<Item = &'a Location>)> {
        let Shape::UnreadRetry(target, Position::Config | Position::Project) = location.shape
        else {
            return None;
        };
        let settings = location.settings_import.as_ref()?;
        let module = settings.module.as_ref()?;
        if location.factory.is_some()
            || location.resolved_projects.is_some()
            || !settings.members.is_empty()
            || !self
                .paths
                .source(self.root, module, self.rule, self.factory_files)?
                .playwright_factory
        {
            return None;
        }
        let path = self.files.iter().find(|path| *path == module)?;
        let entries = &self.facts?.ts.get(path)?.test_reliability;
        let vitest = target == "Vitest test.retry";
        let name = settings.import.name.clone();
        let called = settings.called;
        let matches = move |entry: &&Location| {
            entry.factory.as_deref().is_some_and(|export| {
                // Vitest also invokes a function exported as the config itself.
                export.name == name
                    && export.vitest == vitest
                    && (export.called == called || (vitest && !called))
            })
        };
        let mut found = entries.iter().filter(matches).peekable();
        found.peek()?;
        Some((path, found))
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

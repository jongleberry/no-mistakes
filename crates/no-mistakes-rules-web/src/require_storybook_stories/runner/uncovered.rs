//! What to report about each component that no story covers.
use super::super::skipped::SkippedStories;
use super::super::types::Component;
use super::super::wrapped::WrappedComponents;
use super::super::{component_disabled, file_disabled, GlobMatcher, RULE_ID};
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

/// The reasons why a component needs no story of its own.
pub(super) struct Exemptions<'a> {
    pub(super) covered: &'a BTreeSet<String>,
    pub(super) direct: &'a BTreeSet<String>,
    pub(super) boundary_files: &'a HashSet<PathBuf>,
    pub(super) allow_components: &'a BTreeMap<String, String>,
    pub(super) allow_files: &'a GlobMatcher,
}

impl Exemptions<'_> {
    fn exempts(&self, component: &Component) -> bool {
        self.covered.contains(&component.key)
            || (!component.explicit
                && self.boundary_files.contains(&component.file)
                && !self.direct.contains(&component.key))
            || self.allow_components.contains_key(&component.key)
            || self.allow_files.is_match(&component.project_file)
    }
}

/// What this run could and could not read.
pub(super) struct Evidence<'a> {
    pub(super) root: &'a Path,
    pub(super) session: Option<&'a AnalysisSession>,
    pub(super) shared: &'a CheckFactMap,
    pub(super) defer_suppression: bool,
    pub(super) low: bool,
    pub(super) has_direct: bool,
    pub(super) incomplete_file: Option<(&'a Path, bool)>,
    pub(super) visible_error: bool,
    pub(super) wrapped: &'a WrappedComponents,
}

#[derive(Default)]
pub(super) struct Report {
    pub(super) findings: Vec<RuleFinding>,
    pub(super) unanalyzable: Vec<RuleFinding>,
}

impl Evidence<'_> {
    fn suppressed(&self, component: &Component) -> bool {
        !self.defer_suppression
            && (file_disabled(self.shared, &component.file)
                || component_disabled(self.shared, &component.file, component.line))
    }

    /// A gap in what was read makes a missing story unknown, not missing.
    fn judge(&self, component: Component, skipped: &SkippedStories, report: &mut Report) {
        if let Some(session) = self
            .session
            .filter(|_| self.incomplete_file.is_some() || !skipped.is_empty())
        {
            session.record_check_file_analysis_gap(RULE_ID, &component.file);
        }
        if self.suppressed(&component) {
            return;
        }
        if let Some((failed_file, is_story)) = self.incomplete_file {
            report.unanalyzable.extend((!self.visible_error).then(|| {
                super::super::diagnostics::incomplete_component(
                    self.root,
                    component,
                    failed_file,
                    is_story,
                )
            }));
        } else if !skipped.is_empty() {
            report.unanalyzable.push(skipped.unanalyzable(component));
        } else if self.low && (self.has_direct || !component.explicit) {
            // Without story seeds, only implicit components need boundary analysis.
            report
                .unanalyzable
                .push(super::super::effort::unanalyzable(component));
        } else {
            self.wrapped
                .report(component, &mut report.findings, &mut report.unanalyzable);
        }
    }
}

/// `find_skipped` runs only when some component needs it.
pub(super) fn report(
    components: Vec<Component>,
    exemptions: Exemptions<'_>,
    evidence: Evidence<'_>,
    find_skipped: impl Fn() -> SkippedStories,
) -> Report {
    let skipped = OnceCell::new();
    let mut report = Report::default();
    for component in components {
        if !exemptions.exempts(&component) {
            evidence.judge(component, skipped.get_or_init(&find_skipped), &mut report);
        }
    }
    report
}

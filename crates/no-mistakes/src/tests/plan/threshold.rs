use super::{PlanArgs, TestPlan};
use crate::tests::prepared_plan::PreparedTestPlanRequest;
use std::sync::OnceLock;

const INSTRUCTION: &str = "Run the full suite. Selected ";

#[derive(Clone, Copy, Debug, Default)]
pub enum FullSuiteThreshold {
    #[default]
    Automatic,
    Percent(u8),
    Count(usize),
    Off,
}

impl std::str::FromStr for FullSuiteThreshold {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, String> {
        let invalid =
            || "expected a whole percentage from 0% to 100%, a test count or off".to_owned();
        if value == "off" {
            return Ok(Self::Off);
        }
        if let Some(percent) = value.strip_suffix('%') {
            return percent
                .parse::<u8>()
                .ok()
                .filter(|n| *n <= 100)
                .map(Self::Percent)
                .ok_or_else(invalid);
        }
        value.parse().map(Self::Count).map_err(|_| invalid())
    }
}

/// Internal consumers such as impacted-checks need the individual targets.
/// Only a public plan installs a policy, before discovery starts.
#[derive(Debug, Default)]
pub(in crate::tests) struct PlanOutput {
    pub(super) threshold: Option<FullSuiteThreshold>,
    suite: OnceLock<usize>,
}

impl PlanOutput {
    pub(in crate::tests) fn discover(&self, total: usize) {
        if self.threshold.is_some() {
            self.suite.get_or_init(|| total);
        }
    }

    // A generic or direct-owner plan filters its picks after traversal.
    pub(in crate::tests) fn trace_limit(&self, args: &PlanArgs) -> usize {
        if args.include_glob.is_empty() {
            self.limit()
        } else {
            usize::MAX
        }
    }

    pub(in crate::tests) fn limit(&self) -> usize {
        let Some(&total) = self.suite.get() else {
            return usize::MAX;
        };
        self.limit_for(total)
    }

    fn limit_for(&self, total: usize) -> usize {
        match self.threshold {
            Some(FullSuiteThreshold::Automatic) => (total / 2).max(20),
            Some(FullSuiteThreshold::Percent(p)) => total.saturating_mul(usize::from(p)) / 100,
            Some(FullSuiteThreshold::Count(n)) => n,
            _ => usize::MAX,
        }
    }

    // A Cargo package without discovered readers can contribute runnable
    // fallback entries. Count only those absent from the sorted projection.
    pub(super) fn total(
        &self,
        prepared: &PreparedTestPlanRequest,
        plan: &TestPlan,
        cargo: Option<&crate::tests::configured_plan::CargoPlanView>,
    ) -> usize {
        let total = self.suite.get().copied().unwrap_or_default();
        let Some(view) = cargo.filter(|_| self.limit() != usize::MAX) else {
            return total;
        };
        let files = &view.unfiltered_discovered.tests;
        total
            + plan
                .selected_tests
                .iter()
                .filter(|test| {
                    let path = crate::config::resolve(
                        &prepared.root,
                        std::path::Path::new(&test.test_file),
                    );
                    files.binary_search(&path).is_err()
                })
                .count()
    }

    pub(super) fn exceeded(&self, selected: usize, total: usize) -> bool {
        selected > self.limit_for(total)
    }

    pub(super) fn compact(&self, plan: &mut TestPlan, total: usize) {
        let selected = plan.selected_tests.len();
        if !self.exceeded(selected, total) {
            return;
        }
        let threshold = match self.threshold {
            Some(FullSuiteThreshold::Percent(p)) => format!("{p}%"),
            Some(FullSuiteThreshold::Count(1)) => "1 test".into(),
            Some(FullSuiteThreshold::Count(n)) => format!("{n} tests"),
            _ => "50% (minimum 20 tests)".into(),
        };
        let mut reason = format!(
            "{INSTRUCTION}{selected} of {total} tests, exceeding the threshold of {threshold}."
        );
        if let Some(prior) = plan.fallback_reason.take() {
            reason.push(' ');
            reason.push_str(&prior);
        }
        plan.fallback_triggered = true;
        plan.fallback_reason = Some(reason);
        plan.selected_tests.clear();
        plan.groups.clear();
        plan.unaccounted_changed_files.clear();
    }
}

impl TestPlan {
    pub(in crate::tests) fn require_test_details(&self) -> anyhow::Result<()> {
        if let Some(reason) = self.suite_instruction() {
            anyhow::bail!("{reason} Regenerate the plan with --full-suite-threshold off (fullSuiteThreshold: \"off\" in Node) for individual test details.");
        }
        Ok(())
    }

    pub(in crate::tests) fn suite_instruction(&self) -> Option<&str> {
        self.fallback_reason.as_deref().filter(|reason| {
            self.fallback_triggered
                && self.selected_tests.is_empty()
                && reason.starts_with(INSTRUCTION)
        })
    }
}

pub(in crate::tests) fn discover_slice(
    prepared: &PreparedTestPlanRequest,
    args: &PlanArgs,
    tests: &[std::path::PathBuf],
) -> anyhow::Result<()> {
    let matcher = no_mistakes::codebase::rules::path_filter::GlobMatcher::new(
        &args.include_glob,
        "includeGlob",
    )?;
    prepared.output.discover(if matcher.is_empty() {
        tests.len()
    } else {
        tests
            .iter()
            .filter(|path| matcher.is_match(&super::relative_path(&prepared.root, path)))
            .count()
    });
    Ok(())
}

pub(super) fn discover_union(
    prepared: &PreparedTestPlanRequest,
    matcher: &super::GlobMatcher,
    tests: &super::HashSet<super::PathBuf>,
) {
    prepared.output.discover(if matcher.is_empty() {
        tests.len()
    } else {
        tests
            .iter()
            .filter(|path| matcher.is_match(&super::relative_path(&prepared.root, path)))
            .count()
    });
}

pub(super) fn discover_fallback(
    prepared: &PreparedTestPlanRequest,
    matcher: &super::GlobMatcher,
    plan: &TestPlan,
) {
    prepared.output.discover(
        plan.selected_tests
            .iter()
            .filter(|test| matcher.is_empty() || matcher.is_match(&test.test_file))
            .count(),
    );
}

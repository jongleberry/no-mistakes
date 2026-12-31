use super::size::ReportSizePolicy;
use super::{PlanArgs, TestPlan};
use crate::tests::prepared_plan::PreparedTestPlanRequest;
use std::sync::OnceLock;

#[doc(hidden)]
pub const INSTRUCTION: &str = "Run the full suite. Selected ";

#[derive(Clone, Copy, Debug)]
pub enum FullSuiteThreshold {
    Percent(u8),
    Count(usize),
    Off,
}

impl Default for FullSuiteThreshold {
    fn default() -> Self {
        Self::Percent(50)
    }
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
pub struct PlanOutput {
    pub threshold: Option<FullSuiteThreshold>,
    pub report_size: Option<ReportSizePolicy>,
    suite: OnceLock<usize>,
}

impl PlanOutput {
    #[doc(hidden)]
    pub fn discover(&self, total: usize) {
        if self.threshold.is_some() {
            self.suite.get_or_init(|| total);
        }
    }

    pub fn trace_limit(&self, args: &PlanArgs) -> usize {
        if args.include_glob.is_empty() {
            self.limit()
        } else {
            usize::MAX
        }
    }

    #[doc(hidden)]
    pub fn limit(&self) -> usize {
        let Some(&total) = self.suite.get() else {
            return usize::MAX;
        };
        self.limit_for(total)
    }

    #[doc(hidden)]
    pub fn suite_count(&self) -> usize {
        self.suite.get().copied().unwrap_or_default()
    }

    #[doc(hidden)]
    pub fn limit_for(&self, total: usize) -> usize {
        match self.threshold {
            Some(FullSuiteThreshold::Percent(p)) => total.saturating_mul(usize::from(p)) / 100,
            Some(FullSuiteThreshold::Count(n)) => n,
            _ => usize::MAX,
        }
    }

    pub fn exceeded(&self, selected: usize, total: usize) -> bool {
        selected > self.limit_for(total)
    }
}

impl TestPlan {
    #[doc(hidden)]
    pub fn require_test_details(&self) -> anyhow::Result<()> {
        if let Some(reason) = self.suite_instruction() {
            anyhow::bail!("{reason} Regenerate the plan with --full-suite-threshold off --report-size-limit off (fullSuiteThreshold: \"off\" and reportSizeLimit: \"off\" in Node) for individual test details.");
        }
        Ok(())
    }

    pub fn suite_instruction(&self) -> Option<&str> {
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

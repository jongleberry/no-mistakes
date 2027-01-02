use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{PlaywrightFactPlan, PlaywrightModuleResolution};
use crate::codebase::check_outcome::CheckFailure;
use crate::codebase::rules::rule_set;
use crate::playwright::config;
use std::any::Any;
use std::path::Path;

pub struct PreparedPlaywrightRules {
    fact_plan: PlaywrightFactPlan,
    warnings: Vec<String>,
    failures: Vec<CheckFailure>,
    state: Box<dyn Any + Send + Sync>,
}

impl PreparedPlaywrightRules {
    #[doc(hidden)]
    pub fn from_parts(
        fact_plan: PlaywrightFactPlan,
        warnings: Vec<String>,
        failures: Vec<CheckFailure>,
        state: Box<dyn Any + Send + Sync>,
    ) -> Self {
        Self {
            fact_plan,
            warnings,
            failures,
            state,
        }
    }

    #[doc(hidden)]
    pub fn state(&self) -> &(dyn Any + Send + Sync) {
        self.state.as_ref()
    }

    #[doc(hidden)]
    pub fn fact_plan_ref(&self) -> &PlaywrightFactPlan {
        &self.fact_plan
    }

    pub fn failures(&self) -> &[CheckFailure] {
        &self.failures
    }

    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    pub fn fact_plan(&self) -> PlaywrightFactPlan {
        self.fact_plan.clone()
    }

    pub(crate) fn module_resolution(&self) -> Option<&PlaywrightModuleResolution> {
        self.fact_plan.module_resolution()
    }

    pub fn report_view(
        &self,
        project: Option<&str>,
        app: Option<&str>,
        scan_html_ids: bool,
    ) -> Option<(config::Settings, PlaywrightFactPlan)> {
        (rule_set::web().playwright.report_view)(self, project, app, scan_html_ids)
    }

    pub fn record_check_failures(&self, session: &AnalysisSession) {
        (rule_set::web().playwright.record_check_failures)(self, session);
    }

    pub(crate) fn record_execution_analysis_gaps(&self, root: &Path, session: &AnalysisSession) {
        (rule_set::web().playwright.record_execution_analysis_gaps)(self, root, session);
    }
}

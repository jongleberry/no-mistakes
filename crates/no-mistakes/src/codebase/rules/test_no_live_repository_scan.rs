//! Reject directory enumeration of the live repository reachable from test roots.
#[doc(hidden)]
pub mod config;
#[doc(hidden)]
pub mod rust;

use crate::codebase::rules::rule_set::{self, LiveScanGraphRequest};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;

pub const RULE_ID: &str = super::call_policy::TEST_NO_LIVE_REPOSITORY_SCAN_RULE_ID;
pub(crate) use config::{graph_plan, uses_default_roots};
pub use config::{
    has_native_application, has_rust_application, has_typescript_application,
    vitest_roots_configured,
};
pub use rust::{
    check_native, check_native_findings, check_rust, check_rust_findings, prepare_rust_scans,
};

pub(crate) fn check_with_graph(request: LiveScanGraphRequest<'_>) -> Result<AnalysisDiagnostics> {
    (rule_set::testing()
        .test_no_live_repository_scan
        .check_with_graph)(request)
}

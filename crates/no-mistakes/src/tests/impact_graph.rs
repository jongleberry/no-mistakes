use no_mistakes::codebase::dependencies::graph::DepGraph;
use no_mistakes::codebase::test_discovery::DiscoveredTests;
use no_mistakes::codebase::test_filter::TestFileFilter;
use std::path::PathBuf;

pub struct ImpactGraph {
    pub config_warnings: Vec<super::Warning>,
    pub unread_markdown: Vec<super::unread_markdown::UnreadPage>,
    pub graph: DepGraph,
    pub test_filter: TestFileFilter,
    pub vitest_projects: Vec<no_mistakes::integration_tests::types::ConfigProject>,
    pub jest_projects: Vec<no_mistakes::integration_tests::types::ConfigProject>,
    pub jest_gaps:
        std::collections::BTreeMap<(PathBuf, no_mistakes::integration_tests::types::JestGap), u32>,
    pub vitest_plan_gaps: no_mistakes::integration_tests::runner_config::VitestPlanGaps,
    pub cargo_discovered: Option<DiscoveredTests>,
    pub vitest_discovered: DiscoveredTests,
    pub jest_discovered: DiscoveredTests,
    pub visible_files: crate::fx::PathSet,
}

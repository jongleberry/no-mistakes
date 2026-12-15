use super::AppTextIndex;
use crate::facts::text::AppTextTarget;
use crate::playwright_tests::TestPolicy;
use crate::schema::RouteReachableFiles;

pub struct TextEdgeContext<'a> {
    pub app_text_targets: &'a [AppTextTarget],
    pub app_text_index: &'a AppTextIndex,
    pub route_reachable_files: &'a RouteReachableFiles,
    pub test_policy: TestPolicy,
}

use super::CheckFactPlan;
impl CheckFactPlan {
    pub(crate) fn collect_lint_suppressions(
        &self,
        path: &std::path::Path,
        program: &oxc_ast::ast::Program<'_>,
        source: &str,
    ) -> Option<Box<dyn std::any::Any + Send + Sync>> {
        self.lint_suppression_paths.contains(path).then(|| {
            crate::codebase::rule_analysis_hooks::collect_lint_suppressions(program, source)
        })
    }
}

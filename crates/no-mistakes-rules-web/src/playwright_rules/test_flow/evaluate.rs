use super::{finding, module::Modules, RULE_ID};
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::rules::RuleFinding;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_playwright::schema::ImportRef;
use no_mistakes_playwright::test_flow::{Class, FileFacts};
use std::path::Path;
mod failures;
use failures::{report_failure, report_source_failure};

pub(super) fn check_file<'a>(
    root: &Path,
    file: &'a Path,
    modules: &Modules<'a>,
    session: &AnalysisSession,
    sources: &SourceStore,
) -> Vec<RuleFinding> {
    let Some(prepared) = modules.facts.ts.get(file) else {
        report_source_failure(
            root,
            session,
            sources,
            file,
            "prepared Playwright spec facts are unavailable",
        );
        return Vec::new();
    };
    let Some(module) = prepared.playwright_test_flow.as_ref() else {
        if let Some(error) = prepared.parse_error.as_deref() {
            report_source_failure(root, session, sources, file, error);
        }
        return Vec::new();
    };
    let default_policy = no_mistakes_playwright::test_flow::evaluate::FlowPolicy::default();
    let policy = modules
        .plan
        .flow_policies
        .get(file)
        .unwrap_or(&default_policy);
    no_mistakes_playwright::test_flow::evaluate::check_tests(
        root,
        file,
        modules,
        module,
        policy,
        |line, reason, findings| {
            report_failure(root, session, sources, file, line, reason, findings);
        },
    )
}

impl<'a> no_mistakes_playwright::test_flow::evaluate::Modules<'a> for Modules<'a> {
    fn expect(&self, importer: &'a Path, import: &ImportRef) -> bool {
        self.expect(importer, import)
    }
    fn class(&self, importer: &'a Path, import: &ImportRef) -> Option<(&'a Path, &'a Class)> {
        self.class(importer, import)
    }
    fn registrar(&self, importer: &Path, import: &ImportRef) -> Result<bool, &'static str> {
        self.registrar(importer, import)
    }
    fn file_facts(&self, file: &'a Path) -> Option<&'a FileFacts> {
        self.facts.ts.get(file)?.playwright_test_flow.as_ref()
    }
    fn export(&self, importer: &'a Path, import: &ImportRef) -> Option<(&'a Path, &'a str)> {
        self.local_export(importer, import)
    }
    fn dynamic(
        &self,
        file: &'a Path,
        import: &ImportRef,
    ) -> Result<(&'a Path, &'a str), &'static str> {
        self.dynamic_export(file, import)
    }
    fn const_strings(
        &self,
        file: &'a Path,
    ) -> Option<&'a no_mistakes_core::fx::FxHashMap<oxc_semantic::SymbolId, std::sync::Arc<str>>>
    {
        Some(
            &self
                .facts
                .ts
                .get(file)?
                .playwright_test_flow
                .as_ref()?
                .const_strings,
        )
    }
}

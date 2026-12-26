use super::super::{CheckFileFacts, PlaywrightFactPlan};
use crate::codebase::ts_source::FileIdMap;
use no_mistakes_playwright::playwright_urls::visits::{calls, construction_only, Target, Visit};
use no_mistakes_playwright::test_calls::TestOccurrence;
use std::path::Path;
use std::sync::Arc;

#[derive(Default)]
pub(crate) struct Visits {
    calls: Vec<TestOccurrence<Visit>>,
    targets: Vec<Target>,
}

impl Visits {
    pub(in crate::codebase::check_facts) fn collect(
        plan: Option<&PlaywrightFactPlan>,
        path: &Path,
        program: &oxc_ast::ast::Program<'_>,
        source: &str,
        prepared: (
            Option<&oxc_semantic::SemanticBuilderReturn<'_>>,
            Vec<Target>,
        ),
    ) -> Option<Box<Self>> {
        let plan = plan?;
        let (semantic, mut targets) = prepared;
        let built = &semantic?.semantic;
        let scope = built.scoping();
        for target in &mut targets {
            if !scope
                .get_root_binding(target.export.as_str().into())
                .is_some_and(|id| {
                    !scope.symbol_is_mutated(id)
                        && scope.symbol_redeclarations(id).is_empty()
                        && (target.method.is_none() || construction_only(built, id))
                })
            {
                target.url = None;
            }
        }
        let calls = semantic
            .filter(|_| plan.file(path).is_some())
            .map(|built| calls(program, source, &built.semantic))
            .unwrap_or_default();
        (!calls.is_empty() || !targets.is_empty()).then(|| Box::new(Self { calls, targets }))
    }

    pub(in crate::codebase::check_facts) fn link(
        files: &mut FileIdMap<CheckFileFacts>,
        plan: &PlaywrightFactPlan,
    ) {
        let Some(resolver) = plan.module_resolution() else {
            return;
        };
        for spec in plan.paths() {
            let Some(file) = files.get(spec).and_then(|f| f.visits.as_ref()) else {
                continue;
            };
            let mut urls = Vec::new();
            let mut uncertain = Vec::new();
            for call in &file.calls {
                let visit = &call.value;
                let Some(path) = resolver.support_path(&visit.module, spec) else {
                    continue;
                };
                let Some(target) = files
                    .get(&path)
                    .filter(|m| m.parse_error.is_none())
                    .and_then(|m| m.visits.as_ref())
                    .and_then(|v| {
                        v.targets
                            .iter()
                            .find(|t| t.export == visit.export && t.method == visit.method)
                    })
                else {
                    continue;
                };
                if let Some(url) = target.url.as_ref().filter(|_| visit.certain) {
                    urls.push(TestOccurrence {
                        value: url.clone(),
                        line: call.line,
                        status: call.status,
                        scope: call.scope,
                        test_name: call.test_name.clone(),
                        describe_path: call.describe_path.clone(),
                    });
                } else if call.status != no_mistakes_playwright::test_calls::TestStatus::Skipped {
                    uncertain.push((call.line, visit.export.clone()));
                }
            }
            if let Some(test) = files.get_mut(spec).and_then(|f| f.playwright.as_mut()) {
                test.uncertain_visits = uncertain;
                if urls.is_empty() {
                    continue;
                }
                for variant in test.variants.values_mut() {
                    let values = &mut Arc::make_mut(variant).urls;
                    values.extend_from_slice(&urls);
                    no_mistakes_playwright::test_calls::dedup_occurrences_by_identity(values);
                }
            }
        }
    }
}

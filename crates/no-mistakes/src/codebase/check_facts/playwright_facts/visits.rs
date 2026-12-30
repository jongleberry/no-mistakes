use super::super::{CheckFileFacts, PlaywrightFactPlan};
use crate::codebase::ts_source::FileIdMap;
use no_mistakes_playwright::playwright_urls::visits::{
    calls, construction_only, Candidate, Target, Visit,
};
use no_mistakes_playwright::test_calls::TestOccurrence;
use std::path::Path;
use std::sync::Arc;

#[derive(Default)]
pub(crate) struct Visits {
    calls: Vec<TestOccurrence<Visit>>,
    targets: Vec<Target>,
    pub(super) bindings: super::suites::Bindings,
}

impl Visits {
    pub(in crate::codebase::check_facts) fn collect(
        plan: Option<&PlaywrightFactPlan>,
        path: &Path,
        program: &oxc_ast::ast::Program<'_>,
        source: &str,
        prepared: (
            Option<&oxc_semantic::SemanticBuilderReturn<'_>>,
            Vec<Candidate<'_>>,
        ),
    ) -> Option<Box<Self>> {
        let plan = plan?;
        let (semantic, candidates) = prepared;
        let bindings = if plan.needs_suite_bindings(path, program) {
            super::suites::bindings(program, semantic.map(|s| s.semantic.scoping()), path)
        } else {
            Default::default()
        };
        let Some(built) = semantic.map(|s| &s.semantic) else {
            return (!bindings.is_empty()).then(|| {
                Box::new(Self {
                    bindings,
                    ..Self::default()
                })
            });
        };
        let mut targets = Vec::with_capacity(candidates.len());
        let scope = built.scoping();
        for candidate in candidates {
            let local = candidate.local;
            let Some(mut target) = candidate.resolve(built) else {
                continue;
            };
            if !scope.get_root_binding(local.into()).is_some_and(|id| {
                !scope.symbol_is_mutated(id)
                    && scope.symbol_redeclarations(id).is_empty()
                    && (target.method.is_none() || construction_only(built, id))
            }) {
                target.urls.clear();
                target.uncertain = true;
            }
            targets.push(target);
        }
        let calls = semantic
            .filter(|_| plan.file(path).is_some())
            .map(|built| calls(program, source, &built.semantic))
            .unwrap_or_default();
        (!calls.is_empty() || !targets.is_empty() || !bindings.is_empty()).then(|| {
            Box::new(Self {
                calls,
                targets,
                bindings,
            })
        })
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
                let Some((target, unique)) = resolve(files, resolver, spec, visit) else {
                    continue;
                };
                let certain = unique && visit.certain;
                for url in target.urls.iter().filter(|_| certain) {
                    urls.push(TestOccurrence {
                        suite_path: call.suite_path.clone(),
                        value: url.clone(),
                        line: call.line,
                        status: call.status,
                        scope: call.scope,
                        test_name: call.test_name.clone(),
                        describe_path: call.describe_path.clone(),
                    });
                }
                if (!certain || target.uncertain)
                    && call.status != no_mistakes_playwright::test_calls::TestStatus::Skipped
                {
                    uncertain.push((call.line, visit.export.clone()));
                }
            }
            if let Some(test) = files.get_mut(spec).and_then(|f| f.playwright.as_mut()) {
                test.uncertain_visits.extend(uncertain);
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
        if plan.skip_suite_bindings {
            return;
        }
        let writes = super::suites::imported_writes(files, resolver);
        let empty = super::suites::Writes::default();
        // Classify even specs with no helper calls, after all linked URLs exist.
        for spec in plan.paths() {
            super::suites::link(files, resolver, spec, writes.get(spec).unwrap_or(&empty));
        }
    }
}

// Explicit exports take precedence. Follow competing stars only to identify
// a possible navigation for diagnostics. A cycle never supplies evidence.
fn resolve<'a>(
    files: &'a FileIdMap<CheckFileFacts>,
    resolver: &super::super::PlaywrightModuleResolution,
    spec: &Path,
    visit: &Visit,
) -> Option<(&'a Target, bool)> {
    let path = resolver.support_path(&visit.module, spec)?;
    let mut pending = vec![(path, visit.export.as_str(), true)];
    let mut seen = std::collections::HashSet::new();
    while let Some((path, name, unique)) = pending.pop() {
        if !seen.insert((path.clone(), name)) {
            continue;
        }
        let Some(file) = files.get(&path).filter(|file| file.parse_error.is_none()) else {
            continue;
        };
        if let Some(target) = file.visits.as_ref().and_then(|v| {
            v.targets
                .iter()
                .find(|t| t.export == name && t.method == visit.method)
        }) {
            return Some((target, unique));
        }
        let ts = &file.ts;
        // A class can keep its identity while an intervening module replaces
        // a method. Only transparent re-exports preserve the class proof.
        let unique = unique && (visit.method.is_none() || ts.is_pure_reexport_module);
        let mut follow = |module: &str, local, certain| {
            if let Some(next) = resolver.support_path(module, &path) {
                pending.push((next, local, certain));
            }
        };
        if let Some(binding) = ts.exported_bindings.iter().find(|b| b.exported == name) {
            if let Some(source) = &binding.specifier {
                follow(source, &binding.local, unique);
            } else if let Some(import) = ts
                .imported_bindings
                .iter()
                .find(|i| !i.is_type_only && i.local == binding.local)
            {
                follow(&import.specifier, &import.imported, unique);
            }
        } else if name != "default" {
            for source in &ts.star_reexport_specifiers {
                follow(
                    source,
                    name,
                    unique && ts.star_reexport_specifiers.len() == 1,
                );
            }
        }
    }
    None
}

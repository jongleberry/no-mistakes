use crate::codebase::check_facts::{PlaywrightFactPlan, PlaywrightTestFacts};
use crate::codebase::playwright_facts::test_file_occurrences::{
    CommonOccurrences, VariantOccurrences,
};
use oxc_ast::ast::Program;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

pub(crate) fn collect_playwright_facts(
    path: &Path,
    program: &Program<'_>,
    source: &str,
    fact_plan: &PlaywrightFactPlan,
    semantic: &Option<oxc_semantic::SemanticBuilderReturn<'_>>,
) -> Option<PlaywrightTestFacts> {
    let plan = fact_plan.file(path)?;
    let semantic = &semantic
        .as_ref()
        .expect("prepared Playwright binding projection")
        .semantic;
    let ids = (!fact_plan.skip_dynamic_recovery).then(|| {
        crate::playwright::selectors::extract_playwright::PreparedIds::collect(
            path,
            program,
            semantic,
            fact_plan.source_file_set(),
        )
    });
    let static_templates =
        crate::playwright::playwright_urls::static_templates_from_semantic(semantic);
    let mut uses = Vec::new();
    let mut pending = BTreeMap::new();
    let variants = plan
        .variants()
        .map(|(key, variant)| {
            let (selectors, wrapper_calls, ids) = crate::playwright::selectors::extract_playwright_selector_occurrences_and_wrapper_calls_from_program(
                program,
                source,
                &variant.selector_regexes,
                &key.test_id_attributes,
                &key.selector_wrappers,
                Some(path),
                (fact_plan.module_resolution().map(|m| m as &dyn crate::playwright::selectors::ModuleMatcher), ids.as_ref()),
            );
            if !ids.is_empty() {
                pending.insert(key.clone(), ids);
            }
            let occurrences = VariantOccurrences {
                urls: crate::playwright::playwright_urls::extract_with_static_templates(
                    program,
                    source,
                    &key.navigation_helpers,
                    &static_templates,
                    semantic.scoping(),
                    &mut uses,
                ),
                selectors,
                helper_references: crate::playwright::selectors::extract_playwright_helper_reference_occurrences_from_program(
                    program,
                    source,
                    &wrapper_calls,
                ),
            };
            (key.clone(), Arc::new(occurrences))
        })
        .collect::<BTreeMap<_, _>>();
    // Navigation has already identified candidate registrations, including
    // imported factory results. Reuse their call offsets across variants.
    let common = Arc::new(CommonOccurrences {
        text_locators: crate::playwright::selectors::text_locators::with_registrations(
            program, semantic, &uses,
        ),
    });
    let mut facts = PlaywrightTestFacts::new(common, variants);
    facts.pending_ids = pending;
    facts.suite_uses = uses;
    Some(facts)
}

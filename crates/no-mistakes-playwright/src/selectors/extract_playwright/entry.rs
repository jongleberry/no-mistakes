use super::{PlaywrightSelectorVisitor, WrapperBindings};
use crate::playwright_tests;
use crate::selectors::types::{PlaywrightSelector, SelectorRegexes};
use oxc_ast_visit::Visit;
use std::collections::HashSet;

pub fn extract_playwright_selector_occurrences_from_program(
    program: &oxc_ast::ast::Program<'_>,
    source: &str,
    regexes: &SelectorRegexes,
    test_id_attributes: &[String],
    wrappers: &[crate::schema::PlaywrightSelectorWrapper],
) -> Vec<playwright_tests::TestOccurrence<PlaywrightSelector>> {
    extract_playwright_selector_occurrences_and_wrapper_calls_from_program(
        program,
        source,
        regexes,
        test_id_attributes,
        wrappers,
        None,
        (None, None),
    )
    .0
}

pub fn extract_playwright_selector_occurrences_and_wrapper_calls_from_program(
    program: &oxc_ast::ast::Program<'_>,
    source: &str,
    regexes: &SelectorRegexes,
    test_id_attributes: &[String],
    wrappers: &[crate::schema::PlaywrightSelectorWrapper],
    importing_file: Option<&std::path::Path>,
    (module_resolution, ids): (
        Option<&dyn crate::selectors::ModuleMatcher>,
        Option<&super::PreparedIds>,
    ),
) -> (
    Vec<playwright_tests::TestOccurrence<PlaywrightSelector>>,
    HashSet<u32>,
    Vec<playwright_tests::TestOccurrence<PlaywrightSelector>>,
) {
    let wrapper_bindings =
        WrapperBindings::from_program(program, wrappers, importing_file, module_resolution);
    let mut visitor =
        PlaywrightSelectorVisitor::new(source, regexes, test_id_attributes, wrapper_bindings);
    visitor.ids = ids;
    visitor.visit_program(program);
    playwright_tests::dedup_occurrences_by_identity(&mut visitor.selectors);
    (
        visitor.selectors,
        visitor.wrapper_call_offsets,
        visitor.pending,
    )
}

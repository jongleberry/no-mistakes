use super::SelectorSettings;
use no_mistakes_core::playwright::playwright_tests::{TestOccurrenceScope, TestPolicy};
use no_mistakes_core::tests::diff_parser::DiffFile;
use rayon::prelude::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;

pub(super) fn removed_selectors_per_file(
    diff_files: &[DiffFile],
    attributes: &[String],
) -> BTreeMap<PathBuf, Vec<(String, String)>> {
    let mut out: BTreeMap<PathBuf, Vec<(String, String)>> = BTreeMap::new();
    let Some(re) =
        no_mistakes_core::playwright::selectors::compile_selector_attribute_value_regex(attributes)
    else {
        return out;
    };
    let per_file: Vec<(PathBuf, Vec<(String, String)>)> = diff_files
        .par_iter()
        .filter_map(|df| truly_removed_for_file(&re, df))
        .collect();
    // `collect_changed_files` already absolutizes and normalizes each
    // `DiffFile::path`, so it is used directly as the map key. Sorting via
    // BTreeMap and sorting/dedup of the merged pair list keep the output
    // deterministic across parallel runs.
    for (key, pairs) in per_file {
        out.entry(key).or_default().extend(pairs);
    }
    for pairs in out.values_mut() {
        pairs.sort();
        pairs.dedup();
    }
    out
}

fn truly_removed_for_file(
    re: &regex::Regex,
    df: &DiffFile,
) -> Option<(PathBuf, Vec<(String, String)>)> {
    if df.removed_lines.is_empty() {
        return None;
    }
    // Selector attribute values typically live on a single JSX line, so the
    // primary scan stays on `-` only. The context-augmented pass catches
    // formatter-wrapped attributes (`<Foo\n  data-pw="x"\n/>`) that span
    // multiple lines, and the context-only set guards against attributes
    // present purely on unchanged context lines.
    let removed =
        no_mistakes_core::playwright::selectors::scan_selector_attribute_values_with_regex(
            re,
            &df.removed_lines,
        );
    let removed_with_ctx_lines = df.removed_with_context_in_order();
    let removed_with_ctx: Vec<(String, String)> =
        no_mistakes_core::playwright::selectors::scan_selector_attribute_values_with_regex(
            re,
            &removed_with_ctx_lines,
        );
    let context_only: HashSet<(String, String)> =
        no_mistakes_core::playwright::selectors::scan_selector_attribute_values_with_regex(
            re,
            &df.context_lines,
        )
        .into_iter()
        .collect();
    if removed.is_empty() && removed_with_ctx.is_empty() {
        return None;
    }
    // Same two-set split as `truly_removed_strings`: the `-`-only pass
    // subtracts only `+`-line matches (so an attribute mentioned in a
    // comment context line is still a real removal); the multi-line pass
    // subtracts the symmetric added∪context.
    let added_only: HashSet<(String, String)> =
        no_mistakes_core::playwright::selectors::scan_selector_attribute_values_with_regex(
            re,
            &df.added_lines,
        )
        .into_iter()
        .collect();
    let added_with_ctx_lines = df.added_with_context_in_order();
    let added_with_ctx: HashSet<(String, String)> =
        no_mistakes_core::playwright::selectors::scan_selector_attribute_values_with_regex(
            re,
            &added_with_ctx_lines,
        )
        .into_iter()
        .collect();
    let truly_removed = super::super::hints_domains::collect_truly_removed(
        removed,
        removed_with_ctx,
        &context_only,
        &added_only,
        &added_with_ctx,
    );
    (!truly_removed.is_empty()).then(|| (df.path.clone(), truly_removed))
}

pub(super) fn build_selector_dependents(
    all_tests: &[PathBuf],
    settings: &SelectorSettings,
) -> HashMap<(String, String), Vec<PathBuf>> {
    // Compile regexes with the project's real `html_ids` setting and its
    // `componentTestIds` map so the CSS `#id` shorthand and component-prop
    // CSS attribute selectors (e.g. `page.locator('[data-qa="x"]')`) are
    // picked up. Use the configured test-id attribute list for the
    // `getByTestId` mapping; passing the broader `diff_attributes` would
    // mis-attribute `getByTestId(...)` calls to app-only attributes.
    let regexes = no_mistakes_core::playwright::selectors::compile_selector_regexes_with_html_ids(
        &settings.test_id_attributes,
        &settings.component_test_ids,
        settings.html_ids,
    );
    let per_test: Vec<(PathBuf, Vec<(String, String)>)> = all_tests
        .par_iter()
        .map(|path| {
            (
                path.clone(),
                extract_test_selector_pairs(path, &settings.test_id_attributes, &regexes),
            )
        })
        .collect();
    let mut out: HashMap<(String, String), Vec<PathBuf>> = HashMap::new();
    for (test, pairs) in per_test {
        for pair in pairs {
            out.entry(pair).or_default().push(test.clone());
        }
    }
    for tests in out.values_mut() {
        tests.sort();
        tests.dedup();
    }
    out
}

fn extract_test_selector_pairs(
    path: &std::path::Path,
    test_id_attributes: &[String],
    regexes: &no_mistakes_core::playwright::selectors::SelectorRegexes,
) -> Vec<(String, String)> {
    let Ok(source) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    // Use the real file path so `SourceType::from_path` picks up `.tsx`/`.jsx`
    // and JSX-bearing specs parse cleanly. Treat parse failures as a quiet
    // skip — the goal here is best-effort augmentation, not authoritative
    // analysis, and the playwright analyzer will surface the parse error.
    let occurrences = match no_mistakes_core::ast::with_program(path, &source, |program, source| {
        no_mistakes_core::playwright::selectors::extract_playwright_selector_occurrences_from_program(
            program,
            source,
            regexes,
            test_id_attributes,
            &[],
        )
    }) {
        Ok(occurrences) => occurrences,
        Err(_) => return Vec::new(),
    };
    // Mirror the policy/scope filtering that `analyze_test_occurrences`
    // applies before producing `Edge::Selector`, so a `test.skip(...)` body
    // or a teardown-hook locator does not surface a hint that the normal
    // analyzer would drop.
    let policy = TestPolicy::default();
    let mut pairs: Vec<(String, String)> = Vec::new();
    for occ in occurrences {
        if !policy.allows(occ.status) {
            continue;
        }
        if occ.scope == TestOccurrenceScope::TeardownHook {
            continue;
        }
        if let Some(value) = occ.value.exact_value() {
            pairs.push((occ.value.attribute.clone(), value.to_string()));
        }
    }
    pairs.sort();
    pairs.dedup();
    pairs
}

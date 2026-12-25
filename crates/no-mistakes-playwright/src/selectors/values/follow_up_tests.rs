use super::{collect_static_export_values, Access, FileValues, StaticExportCache};
use crate::selectors::{
    collect_app_selectors_from_candidates, compile_selector_regexes, extract_app_selectors,
    extract_app_selectors_from_program_from_visible_deferred,
    extract_app_selectors_with_regexes_from_visible,
    extract_app_selectors_with_regexes_from_visible_cached,
};
use crate::test_support::fixture_path;
use no_mistakes_ts_analysis::playwright_selectors::Certainty;
use no_mistakes_ts_analysis::source_access::{JsonParseOutcome, SourceAccess, SourceReadOutcome};
use no_mistakes_ts_facts::fx::PathSet;
use no_mistakes_ts_facts::path_norm::normalize_path;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

fn snippet(parts: &[&str]) -> PathBuf {
    let mut all = vec!["ast-snippets", "selectors"];
    all.extend_from_slice(parts);
    normalize_path(&fixture_path(&all))
}

#[derive(Default)]
struct ReadCountSourceAccess {
    reads: Mutex<HashMap<PathBuf, usize>>,
}

impl ReadCountSourceAccess {
    fn count(&self, path: &Path) -> usize {
        let key = normalize_path(path);
        *self.reads.lock().unwrap().get(&key).unwrap_or(&0)
    }
}

impl SourceAccess for ReadCountSourceAccess {
    fn read_path(&self, path: &Path) -> SourceReadOutcome {
        let key = normalize_path(path);
        *self.reads.lock().unwrap().entry(key).or_default() += 1;
        std::fs::read_to_string(path)
            .map(Arc::<str>::from)
            .map_err(Arc::new)
    }

    fn read_source_path(&self, path: &Path) -> SourceReadOutcome {
        self.read_path(path)
    }

    fn parse_json_path(&self, path: &Path) -> JsonParseOutcome {
        let text = self
            .read_path(path)
            .map_err(no_mistakes_ts_analysis::source_access::JsonLoadError::Io)?;
        let value = serde_json::from_str(&text).map_err(|e| {
            no_mistakes_ts_analysis::source_access::JsonLoadError::Syntax(Arc::new(e))
        })?;
        Ok(Arc::new(value))
    }
}

#[test]
fn imported_file_exports_are_evaluated_once_per_file_and_per_run() {
    let page = snippet(&["dynamic-cross-file", "page.tsx"]);
    let mixed = snippet(&["dynamic-cross-file", "mixed.tsx"]);
    let selectors_file = page.with_file_name("selectors.ts");
    let visible: PathSet = [page.clone(), selectors_file.clone()].into_iter().collect();
    let regexes = compile_selector_regexes(&["data-pw".to_string()], &BTreeMap::new());

    let single_store = ReadCountSourceAccess::default();
    let source = single_store.read_path(&page).unwrap();
    let extracted = extract_app_selectors_with_regexes_from_visible(
        &page,
        &source,
        &regexes,
        &visible,
        Some(&single_store),
    )
    .unwrap();
    assert!(!extracted.is_empty());
    assert_eq!(single_store.count(&selectors_file), 1);

    let shared_store = ReadCountSourceAccess::default();
    let shared_cache = StaticExportCache::default();
    for file in [&page, &mixed] {
        let source = shared_store.read_path(file).unwrap();
        extract_app_selectors_with_regexes_from_visible_cached(
            file,
            &source,
            &regexes,
            &visible,
            Some(&shared_store),
            &shared_cache,
        )
        .unwrap();
    }
    assert_eq!(shared_store.count(&selectors_file), 1);

    let batch_store = ReadCountSourceAccess::default();
    let all = collect_app_selectors_from_candidates(
        vec![page, mixed, selectors_file.clone()],
        &["data-pw".to_string()],
        Some(&batch_store),
    )
    .unwrap();
    // Once to scan `selectors.ts` as a candidate, once to load its exports.
    assert_eq!(batch_store.count(&selectors_file), 2);
    let values: Vec<_> = all.iter().map(|s| s.display_value()).collect();
    assert!(values.contains(&"imported-const".to_string()));
    assert!(values.contains(&"imported-obj-a".to_string()));
    assert!(values.contains(&"imported-fn-val".to_string()));
    assert!(values.contains(&"local".to_string()));
}

#[test]
fn shadowed_prop_default_is_ignored_while_unshadowed_twin_is_kept() {
    let path = snippet(&["shadowed-prop-default.tsx"]);
    let source = std::fs::read_to_string(&path).unwrap();
    let attrs = vec!["data-testid".to_string()];

    let max_selectors = extract_app_selectors(&path, &source, &attrs, &BTreeMap::new()).unwrap();
    let mut max_values: Vec<_> = max_selectors
        .iter()
        .map(|s| (s.display_value(), s.recovered, s.certainty))
        .collect();
    max_values.sort();
    assert_eq!(
        max_values,
        vec![
            ("kept-row".to_string(), false, Certainty::Sure),
            ("{id}".to_string(), false, Certainty::Sure),
            ("{id}".to_string(), false, Certainty::Sure),
            ("{id}".to_string(), false, Certainty::Sure),
        ]
    );
    assert!(!max_selectors
        .iter()
        .any(|s| s.display_value() == "shadowed-row"));

    let regexes = compile_selector_regexes(&attrs, &BTreeMap::new());
    let visible: PathSet = [path.clone()].into_iter().collect();
    let low_selectors = crate::ast::with_program(&path, &source, |program, source| {
        extract_app_selectors_from_program_from_visible_deferred(
            &path,
            source,
            &FileValues::new(&path, program),
            &regexes,
            &visible,
            false,
        )
    })
    .unwrap();
    let kept = low_selectors
        .iter()
        .filter(|s| s.display_value() == "kept-row")
        .collect::<Vec<_>>();
    assert_eq!(kept.len(), 1);
    assert!(kept[0].is_literal_exact());
    assert!(!kept[0].recovered);
    assert_eq!(kept[0].certainty, Certainty::Sure);
    assert!(!low_selectors
        .iter()
        .any(|s| s.display_value() == "shadowed-row"));
    assert_eq!(
        low_selectors
            .iter()
            .filter(|s| s.display_value() == "{id}" && s.unsupported_dynamic())
            .count(),
        3
    );
}

#[test]
fn member_writes_through_satisfies_are_recorded_with_quiet_twins() {
    let path = snippet(&["satisfies-write.tsx"]);
    let source = std::fs::read_to_string(&path).unwrap();
    let attrs: Vec<String> = [
        "data-written",
        "data-written-any",
        "data-kept",
        "data-read",
        "data-assigned",
        "data-source",
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    let selectors = extract_app_selectors(&path, &source, &attrs, &BTreeMap::new()).unwrap();
    let by_attr = |name: &str| -> Vec<_> {
        let mut found: Vec<_> = selectors
            .iter()
            .filter(|s| s.attribute == name)
            .map(|s| (s.display_value(), s.certainty))
            .collect();
        found.sort();
        found
    };
    assert_eq!(
        by_attr("data-written"),
        vec![("{WRITTEN.save}".to_string(), Certainty::Sure)]
    );
    assert_eq!(
        by_attr("data-written-any"),
        vec![
            ("satisfies-other".to_string(), Certainty::Sure),
            ("satisfies-written".to_string(), Certainty::Partial),
        ]
    );
    assert_eq!(
        by_attr("data-kept"),
        vec![("satisfies-kept".to_string(), Certainty::Sure)]
    );
    assert_eq!(
        by_attr("data-read"),
        vec![("satisfies-kept".to_string(), Certainty::Sure)]
    );
    assert_eq!(
        by_attr("data-assigned"),
        vec![("{ASSIGNED.save}".to_string(), Certainty::Sure)]
    );
    assert_eq!(
        by_attr("data-source"),
        vec![("satisfies-source".to_string(), Certainty::Sure)]
    );
}

#[test]
fn member_writes_through_angle_bracket_type_assertions_are_recorded() {
    let path = snippet(&["type-assertion-write.ts"]);
    let source = std::fs::read_to_string(&path).unwrap();
    let exports = crate::ast::with_program(&path, &source, |program, _| {
        collect_static_export_values(&FileValues::new(&path, program))
    })
    .unwrap();
    assert!(exports
        .read("ASSERTED_WRITTEN", &Access::Member("save".to_string()))
        .is_empty());
    let mut members: Vec<_> = exports
        .read("ASSERTED_WRITTEN", &Access::Members)
        .into_iter()
        .map(|v| (v.text, v.certainty))
        .collect();
    members.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        members,
        vec![
            ("asserted-other".to_string(), Certainty::Sure),
            ("asserted-written".to_string(), Certainty::Partial),
        ]
    );
    let kept = exports.read("ASSERTED_KEPT", &Access::Member("save".to_string()));
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].text, "asserted-kept");
    assert_eq!(kept[0].certainty, Certainty::Sure);
}

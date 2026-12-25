use crate::selectors::{
    collect_app_selectors_from_candidates, compile_selector_regexes,
    extract_app_selectors_with_regexes_from_visible,
    extract_app_selectors_with_regexes_from_visible_cached, StaticExportCache,
};
use crate::test_support::fixture_path;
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

use no_mistakes_core::codebase::check_facts::{CheckFactMap, CheckFileFacts};
use std::path::PathBuf;
use std::sync::Arc;

pub(crate) fn ensure_installed() {
    no_mistakes_core::codebase::rules::rule_set::install_web_for_tests(&crate::RULES);
}

pub(crate) fn playwright_fixture_path(segments: &[&str]) -> PathBuf {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases");
    for segment in segments {
        path = path.join(segment);
    }
    path = path.join("fixture");
    no_mistakes_core::codebase::ts_resolver::normalize_path(&path)
}

pub(crate) fn check_fact_map(
    files: Vec<PathBuf>,
    entries: impl IntoIterator<Item = (PathBuf, Arc<CheckFileFacts>)>,
) -> CheckFactMap {
    let mut map = CheckFactMap::default();
    map.files = files;
    for (path, facts) in entries {
        map.ts.insert(path, facts);
    }
    map
}

pub(crate) fn file_facts(build: impl FnOnce(&mut CheckFileFacts)) -> Arc<CheckFileFacts> {
    let mut facts = CheckFileFacts::default();
    build(&mut facts);
    Arc::new(facts)
}

use super::CheckFactMap;

thread_local! {
    static COMPOSITIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub(super) fn record() {
    COMPOSITIONS.with(|count| count.set(count.get() + 1));
}

macro_rules! record_view_composition {
    () => {
        composition_metrics_tests::record()
    };
}

impl CheckFactMap {
    pub(crate) fn view_composition_count() -> usize {
        COMPOSITIONS.with(std::cell::Cell::get)
    }
}

#[test]
fn compose_view_filters_vitest_exclude_imports_for_filling_and_overwrite() {
    use crate::codebase::ts_source::facts::TsFileFacts;
    use std::path::PathBuf;
    use std::sync::Arc;

    let a = PathBuf::from("src/a.ts");
    let b = PathBuf::from("src/b.ts");
    let p = PathBuf::from("src/p.ts");

    let mut primary = CheckFactMap::default();
    primary
        .ts
        .insert(a.clone(), Arc::new(TsFileFacts::default()));
    primary
        .vitest_exclude_imports
        .insert(a.clone(), Default::default());
    primary
        .vitest_exclude_imports
        .insert(p.clone(), Default::default());

    let mut supplemental = CheckFactMap::default();
    supplemental
        .ts
        .insert(a.clone(), Arc::new(TsFileFacts::default()));
    supplemental
        .ts
        .insert(b.clone(), Arc::new(TsFileFacts::default()));
    supplemental
        .vitest_exclude_imports
        .insert(a.clone(), Default::default());
    supplemental
        .vitest_exclude_imports
        .insert(b.clone(), Default::default());

    let filled = primary.fact_view_filling_missing(&supplemental);
    assert!(filled.vitest_exclude_imports.contains_key(&a));
    assert!(filled.vitest_exclude_imports.contains_key(&b));
    assert!(filled.vitest_exclude_imports.contains_key(&p));

    let overwritten = primary.view_with_supplemental(&supplemental, Vec::new());
    assert!(overwritten.vitest_exclude_imports.contains_key(&a));
    assert!(overwritten.vitest_exclude_imports.contains_key(&b));
    assert!(overwritten.vitest_exclude_imports.contains_key(&p));
}

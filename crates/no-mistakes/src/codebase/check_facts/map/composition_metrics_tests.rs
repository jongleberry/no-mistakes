use super::{composition_metrics, CheckFactMap};

#[test]
fn compose_view_filters_vitest_exclude_imports_for_filling_and_overwrite() {
    use std::path::PathBuf;

    let a = PathBuf::from("src/a.ts");
    let b = PathBuf::from("src/b.ts");
    let p = PathBuf::from("src/p.ts");

    let mut primary = CheckFactMap::default();
    primary.ts.insert(a.clone(), Default::default());
    primary
        .vitest_exclude_imports
        .insert(a.clone(), Default::default());
    primary
        .vitest_exclude_imports
        .insert(p.clone(), Default::default());

    let mut supplemental = CheckFactMap::default();
    supplemental.ts.insert(a.clone(), Default::default());
    supplemental.ts.insert(b.clone(), Default::default());
    supplemental
        .vitest_exclude_imports
        .insert(a.clone(), Default::default());
    supplemental
        .vitest_exclude_imports
        .insert(b.clone(), Default::default());

    let before = composition_metrics::count();
    let filled = primary.fact_view_filling_missing(&supplemental);
    assert!(filled.vitest_exclude_imports.contains_key(&a));
    assert!(filled.vitest_exclude_imports.contains_key(&b));
    assert!(filled.vitest_exclude_imports.contains_key(&p));

    let overwritten = primary.view_with_supplemental(&supplemental, Vec::new());
    assert!(overwritten.vitest_exclude_imports.contains_key(&a));
    assert!(overwritten.vitest_exclude_imports.contains_key(&b));
    assert!(overwritten.vitest_exclude_imports.contains_key(&p));
    assert_eq!(composition_metrics::count(), before + 2);
}

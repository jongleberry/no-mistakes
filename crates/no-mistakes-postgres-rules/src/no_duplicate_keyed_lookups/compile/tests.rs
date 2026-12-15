use super::*;

#[test]
fn rejects_invalid_globs() {
    let invalid_include = Options {
        include: vec!["[".to_owned()],
        ..Default::default()
    };
    assert!(compile_selection(&invalid_include).is_err());

    let invalid_exclude = Options {
        exclude: vec!["[".to_owned()],
        ..Default::default()
    };
    assert!(compile_selection(&invalid_exclude).is_err());
}

#[test]
fn filters_embedded_sources_by_include() {
    let with_include = compile_selection(&Options {
        include: vec!["src/**/*.ts".to_owned()],
        ..Default::default()
    })
    .unwrap();
    assert!(with_include.includes("src/db.ts", false, true));
    assert!(!with_include.includes("other/db.ts", false, true));
}

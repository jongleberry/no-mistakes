use super::is_only_read;

#[test]
fn string_search_and_array_copies_do_not_expose_the_list() {
    for usage in [
        "names.indexOf('dogs', 1)",
        "new Set(['extra', ...names])",
        "const copy = [...names]; copy.push('extra')",
    ] {
        let source = format!("import {{ names }} from './lists.mts'; {usage}");
        assert!(is_only_read(&source, "names", true), "{usage}");
        assert!(!is_only_read(&source, "names", false), "{usage}");
    }
}

#[test]
fn string_search_and_copy_do_not_excuse_other_uses() {
    for usage in [
        "const method = names.indexOf",
        "names.indexOf = replacement",
        "capture(...names)",
        "new Collection(...names)",
        "names.indexOf('dogs'); names.push('extra')",
        "const copy = [...names]; capture(names)",
    ] {
        let source = format!("import {{ names }} from './lists.mts'; {usage}");
        assert!(!is_only_read(&source, "names", true), "{usage}");
    }
}

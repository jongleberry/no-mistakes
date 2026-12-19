use super::tests::{mutated, shared};
#[test]
fn callback_row_writes_mutate_the_iterated_array() {
    let source = r#"
        const SOURCES = [{ name: 'feed' }];
        SOURCES.forEach((row) => {
            row.name = 'renamed';
        });
    "#;
    assert_eq!(mutated(source), ["SOURCES"]);
    assert_eq!(shared(source), ["SOURCES"]);
}

#[test]
fn callback_row_writes_count_in_every_method() {
    for method in ["map", "filter", "flatMap", "find", "forEach"] {
        let source = format!(
            "const SOURCES = [{{ name: 'feed' }}];\n\
             SOURCES.{method}((row) => row.name = 'renamed');",
        );
        assert_eq!(mutated(&source), ["SOURCES"], "{method}");
        assert_eq!(shared(&source), ["SOURCES"], "{method}");
    }
}

#[test]
fn read_only_callbacks_do_not_mutate_the_iterated_array() {
    let source = r#"
        const SOURCES = [{ name: 'feed' }];
        const labels = [];
        SOURCES.forEach((row) => {
            const label = `${row.name}`;
            labels.push(label);
        });
        SOURCES.map((row) => row.name);
    "#;
    assert_eq!(mutated(source), ["labels"]);
    assert!(shared(source).is_empty());
}

#[test]
fn reassigning_a_callback_row_does_not_mutate_the_iterated_array() {
    let source = r#"
        const SOURCES = [{ name: 'feed' }];
        SOURCES.forEach((row) => {
            row = { name: 'renamed' };
        });
    "#;
    assert_eq!(mutated(source), Vec::<String>::new());
}

#[test]
fn a_shadowing_inner_callback_row_does_not_mutate_the_outer_array() {
    let source = r#"
        const SOURCES = [{ name: 'feed' }];
        const local = [{ name: 'archive' }];
        SOURCES.forEach((row) => {
            local.forEach((row) => {
                row.name = 'renamed';
            });
        });
    "#;
    assert_eq!(mutated(source), ["local"]);
    assert_eq!(shared(source), ["local"]);
}

#[test]
fn handing_a_callback_row_to_a_call_mutates_the_iterated_array() {
    let source = r#"
        const SOURCES = [{ name: 'feed' }];
        SOURCES.forEach((row) => {
            rename(row);
        });
    "#;
    assert_eq!(mutated(source), ["SOURCES"]);
    assert_eq!(shared(source), ["SOURCES"]);
}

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

#[test]
fn a_seeded_reduce_accumulator_is_not_a_row() {
    let source = r#"
        const SOURCES = [{ name: 'feed' }];
        SOURCES.reduce((counts, row) => {
            counts[row.name] = (counts[row.name] ?? 0) + 1;
            return counts;
        }, {});
    "#;
    assert_eq!(mutated(source), Vec::<String>::new());
}

#[test]
fn reducer_row_writes_mutate_the_iterated_array() {
    let source = r#"
        const SOURCES = [{ name: 'feed' }];
        SOURCES.reduce((counts, row) => {
            row.name = 'renamed';
            return counts;
        }, {});
    "#;
    assert_eq!(mutated(source), ["SOURCES"]);
    assert_eq!(shared(source), ["SOURCES"]);
}

#[test]
fn an_unseeded_reduce_accumulator_can_be_a_row() {
    let source = r#"
        const SOURCES = [{ name: 'feed' }, { name: 'archive' }];
        SOURCES.reduce((longest, row) => {
            longest.name = 'renamed';
            return row;
        });
    "#;
    assert_eq!(mutated(source), ["SOURCES"]);
    assert_eq!(shared(source), ["SOURCES"]);
}

#[test]
fn sort_comparator_writes_mutate_the_iterated_array() {
    let source = r#"
        const SOURCES = [{ name: 'feed' }, { name: 'archive' }];
        SOURCES.sort((left, right) => {
            left.name = 'renamed';
            return 0;
        });
    "#;
    assert_eq!(mutated(source), ["SOURCES"]);
    assert_eq!(shared(source), ["SOURCES"]);
}

#[test]
fn callback_row_writes_reach_the_root_through_method_chains() {
    let source = r#"
        const SOURCES = [{ name: 'feed' }];
        SOURCES.slice().forEach((row) => {
            row.name = 'renamed';
        });
    "#;
    assert_eq!(mutated(source), ["SOURCES"]);
    assert_eq!(shared(source), ["SOURCES"]);
}

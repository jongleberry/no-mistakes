use super::{mutated, shared};

#[test]
fn reducer_rows_reach_a_seeded_accumulator_that_returns_its_element() {
    let source = r#"
        const SOURCES = [{ name: 'feed' }];
        SOURCES.reduce((acc, row) => {
            acc.name = 'renamed';
            return row;
        }, {});
    "#;
    assert_eq!(mutated(source), ["SOURCES"]);
    assert_eq!(shared(source), ["SOURCES"]);
}

#[test]
fn reducer_rows_reach_an_accumulator_returned_by_an_expression_body() {
    let source = r#"
        const SOURCES = [{ name: 'feed' }];
        SOURCES.reduce((acc, row) => (acc.name = 'renamed', row), {});
    "#;
    assert_eq!(mutated(source), ["SOURCES"]);
    assert_eq!(shared(source), ["SOURCES"]);
}

#[test]
fn a_nested_function_returning_the_element_is_not_the_reducer_return() {
    let source = r#"
        const SOURCES = [{ name: 'feed' }];
        SOURCES.reduce((acc, row) => {
            const pick = () => row;
            acc.total = (acc.total ?? 0) + 1;
            return acc;
        }, {});
    "#;
    assert_eq!(mutated(source), Vec::<String>::new());
}

#[test]
fn an_independent_seeded_accumulator_is_not_a_row() {
    let source = r#"
        const SOURCES = [{ name: 'feed' }];
        SOURCES.reduce((acc, row) => {
            acc.total = (acc.total ?? 0) + 1;
            return acc;
        }, {});
    "#;
    assert_eq!(mutated(source), Vec::<String>::new());
}

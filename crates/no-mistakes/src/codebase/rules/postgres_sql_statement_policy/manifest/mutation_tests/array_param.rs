use super::{mutated, shared};

#[test]
fn writes_through_the_array_parameter_mutate_the_receiver() {
    let source = r#"
        const SOURCES = [{ name: 'feed' }];
        SOURCES.forEach((row, index, rows) => {
            rows[0].name = 'renamed';
        });
    "#;
    assert_eq!(mutated(source), ["SOURCES"]);
    assert_eq!(shared(source), ["SOURCES"]);
}

#[test]
fn slot_writes_through_the_array_parameter_mutate_but_do_not_share() {
    let source = r#"
        const SOURCES = [{ name: 'feed' }];
        SOURCES.forEach((row, index, rows) => {
            rows[0] = { name: 'renamed' };
        });
    "#;
    assert_eq!(mutated(source), ["SOURCES"]);
    assert!(shared(source).is_empty());
}

#[test]
fn reassigning_the_array_parameter_writes_nothing() {
    let source = r#"
        const SOURCES = [{ name: 'feed' }];
        SOURCES.forEach((row, index, rows) => {
            rows = [];
        });
    "#;
    assert_eq!(mutated(source), Vec::<String>::new());
}

#[test]
fn writes_through_a_nested_member_array_callback_mutate_the_source() {
    let source = r#"
        const SOURCES = [{ tags: [{ label: 'one' }] }];
        SOURCES[0].tags.forEach((tag) => {
            tag.label = 'renamed';
        });
    "#;
    assert_eq!(mutated(source), ["SOURCES"]);
    assert_eq!(shared(source), ["SOURCES"]);
}

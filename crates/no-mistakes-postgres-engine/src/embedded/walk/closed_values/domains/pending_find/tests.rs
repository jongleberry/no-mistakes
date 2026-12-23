use super::{row_item, truthiness_key};
use crate::embedded::walk::closed_values::domains::filters::Predicate;
use std::collections::BTreeMap;

#[test]
fn a_bare_object_row_is_truthy_and_equals_no_string() {
    let row = BTreeMap::from([
        ("name".to_owned(), "a".to_owned()),
        (truthiness_key("days"), String::new()),
    ]);
    let item = |field: &str| row_item(&row, field);
    assert!(Predicate::Truthy(String::new()).keeps(&item));
    let same_as_text = Predicate::Compare {
        key: "a".to_owned(),
        equal: true,
    };
    assert!(!same_as_text.keeps(&item));
    assert!(!Predicate::Truthy("days".to_owned()).keeps(&item));
    assert!(!Predicate::Truthy("absent".to_owned()).keeps(&item));
}

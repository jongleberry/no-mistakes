use super::{by_name, read_fixture};
#[test]
fn native_decisions_stay_in_their_own_callable() {
    let parse = |file| no_mistakes_metrics::native::collect(&read_fixture(file), file).unwrap();
    let cs = parse("Branch.cs");
    assert_eq!(cs.standard.len(), 8, "{:?}", cs.standard);
    assert_eq!(by_name(&cs.standard, "Branch::Branch"), 2);
    assert_eq!(by_name(&cs.standard, "Branch::Pick"), 3);
    assert_eq!(by_name(&cs.optional_chaining, "Branch::Pick"), 4);
    assert_eq!(by_name(&cs.standard, "Branch::Pick::closure#1"), 2);
    assert_eq!(by_name(&cs.standard, "Branch::Plain"), 1);
    assert_eq!(by_name(&cs.standard, "Branch::operator+"), 3);
    assert_eq!(by_name(&cs.standard, "Branch::operator int"), 3);
    assert_eq!(by_name(&cs.standard, "Branch::~Branch"), 3);
    assert_eq!(by_name(&cs.standard, "Branch::operator-"), 1);
    assert!(
        !cs.standard
            .iter()
            .any(|function| function.name == "OperatorContract::operator+"),
        "bodyless operators must stay unscored: {:?}",
        cs.standard
    );
    let swift = parse("Branch.swift");
    assert_eq!(swift.standard.len(), 3, "{:?}", swift.standard);
    assert_eq!(by_name(&swift.standard, "pick"), 4);
    assert_eq!(by_name(&swift.standard, "pick::closure#1"), 2);
    assert_eq!(by_name(&swift.standard, "plain"), 1);
}

#[test]
fn swift_optional_type_is_not_an_optional_access() {
    let file = "Optional.swift";
    let metrics = no_mistakes_metrics::native::collect(&read_fixture(file), file).unwrap();
    assert_eq!(by_name(&metrics.standard, "size"), 2);
    assert_eq!(by_name(&metrics.standard, "unwrap"), 2);
    assert_eq!(by_name(&metrics.optional_chaining, "size"), 3);
}

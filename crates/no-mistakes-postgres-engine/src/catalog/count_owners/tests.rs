use super::count_compatible;

#[test]
fn only_numeric_counter_types_are_count_compatible() {
    for kind in [
        "integer",
        "BigInt",
        " smallint ",
        "int4",
        "numeric",
        "numeric(10,0)",
    ] {
        assert!(count_compatible(kind), "{kind}");
    }
    for kind in ["date", "numeric_like", "timestamp", "text", "interval"] {
        assert!(!count_compatible(kind), "{kind}");
    }
}

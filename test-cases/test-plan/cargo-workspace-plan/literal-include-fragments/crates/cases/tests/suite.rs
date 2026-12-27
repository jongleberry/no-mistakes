#[test]
fn covers_literal_fragments() {
    let rows = [
        include!("cases/view_cases.rs").as_slice(),
        include!("cases/build.rs").as_slice(),
        include!("cases/predicate_cases.rs").as_slice(),
    ];
    for group in rows {
        for (label, config) in group {
            assert_eq!(cases::normalize(label), *label);
            assert!(config.ends_with(".yml"));
        }
    }
}

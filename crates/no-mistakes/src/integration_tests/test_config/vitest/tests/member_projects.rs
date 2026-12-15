use super::{fixture_dir, parse_with_unresolved};

#[test]
fn member_reexport_and_call_shapes_stay_precise_or_unresolved() {
    let root = fixture_dir("siblings");
    for file in [
        "static-local-member-root.config.mts",
        "static-imported-member-root.config.mts",
        "static-namespace-member-root.config.mts",
        "static-spread-import-member.config.mts",
        "static-bound-arrow-spread.config.mts",
        "static-empty-body-fn-spread.config.mts",
        "static-imported-fn-spread.config.mts",
        "static-spread-member-options.config.mts",
        "static-spread-call-options.config.mts",
        "reexport-unit-options.config.mts",
        "reexport-root.config.mts",
        "barrel-root.config.mts",
    ] {
        let (projects, unresolved) = parse_with_unresolved(&root, file);
        assert!(unresolved.is_empty(), "{file}: {unresolved:?}");
        let names: Vec<_> = projects
            .iter()
            .filter_map(|project| project.policy_name.as_deref())
            .collect();
        assert_eq!(names, vec!["plain"], "{file}");
    }
    for file in [
        "projects-call-with-args.config.mts",
        "missing-spread-options.config.mts",
    ] {
        let (_projects, unresolved) = parse_with_unresolved(&root, file);
        assert!(!unresolved.is_empty(), "{file}");
    }
}

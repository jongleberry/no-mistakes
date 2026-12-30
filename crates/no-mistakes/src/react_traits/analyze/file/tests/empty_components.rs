use super::analyze_file;
use super::*;

#[test]
fn empty_component_proof_preserves_complete_file_analysis_and_skips_detail_work() {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            FULL_COMPONENT_ANALYSIS.with(|value| value.set(false));
        }
    }
    let saved = crate::test_support::materialize_saved_fixture(&fixture(
        "react-traits-components",
        "empty-proof",
    ));
    let root = saved.path();
    for (name, components) in [
        ("service.mts", 0),
        ("helper.mts", 0),
        ("Upper.tsx", 2),
        ("Anonymous.tsx", 1),
        ("Class.tsx", 1),
        ("reexport.tsx", 0),
        ("local-reexport.tsx", 1),
        ("jsx-without-component.tsx", 0),
        ("Parent.tsx", 1),
        ("Child.tsx", 1),
    ] {
        let run = |full| {
            FULL_COMPONENT_ANALYSIS.with(|value| value.set(full));
            let _restore = Restore;
            let observer = crate::diagnostics::InvocationObserver::new(true);
            let result = crate::diagnostics::with_observer(Some(observer.clone()), || {
                analyze_file(&root.join("src").join(name), root, None).unwrap()
            });
            let passes = observer
                .snapshot()
                .work
                .get("react.detail_passes")
                .copied()
                .unwrap_or(0);
            (
                serde_json::to_value(result.components.as_ref()).unwrap(),
                passes,
            )
        };
        let (before, old_passes) = run(true);
        let (after, new_passes) = run(false);
        assert_eq!(after, before, "{name}");
        assert_eq!(after.as_array().unwrap().len(), components, "{name}");
        assert_eq!(old_passes, 1, "{name}");
        assert_eq!(new_passes, u64::from(components != 0), "{name}");
    }
}

use super::*;
use crate::tests::impact::generate_impact_plan;
use clap::Parser;

#[derive(Parser)]
struct Cli {
    #[command(flatten)]
    impact: ImpactArgs,
}

#[test]
fn a_test_behind_an_unreadable_folder_is_impacted() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/unreadable-launch-plan"),
    );
    let root = root.to_str().unwrap();
    for (queried, test) in [
        ("app/moved.mjs", "shell.test.ts"),
        // Named by a launch, and not on disk, as after a deletion.
        ("gone/launched.mjs", "direct.test.ts"),
    ] {
        let args = ["impact", "--root", root, queried];
        let plan = generate_impact_plan(&Cli::parse_from(args).impact).unwrap();
        let [selected] = plan.selected_tests.as_slice() else {
            panic!("{queried}: {plan:#?}");
        };
        assert_eq!(selected.test_file, test, "{queried}");
        let via = &selected.reasons[0].via;
        assert!(via.contains(&"unreadable-launch".to_string()), "{via:?}");
    }
}

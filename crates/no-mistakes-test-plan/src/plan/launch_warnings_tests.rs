use super::super::{generate_plan, PlanArgs};
use super::*;
use clap::Parser;
use std::path::PathBuf;

#[derive(Parser)]
struct Cli {
    #[command(flatten)]
    plan: PlanArgs,
}

#[test]
fn a_changed_file_behind_an_unreadable_folder_is_warned_about() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/ast-snippets/ts-process-spawn/launch-forms"),
    );
    let root = root.to_str().unwrap();
    let kind = no_mistakes_core::tests::unresolved_config::warning_type(
        TsConfigDiagnosticKind::UnreadableLaunchFolder,
    );
    let warned = |changed: &str| {
        let args = [
            "plan",
            "--root",
            root,
            "--changed-file",
            changed,
            "--unresolved-config",
            "error",
        ];
        let plan = generate_plan(&Cli::parse_from(args).plan).unwrap();
        assert!(!plan.fallback_triggered);
        plan.warnings
            .iter()
            .filter(|warning| warning.r#type == kind)
            .map(|warning| (warning.file.clone(), warning.line))
            .collect::<Vec<_>>()
    };

    let warnings = warned("q-unreadable.mjs");
    assert_eq!(warnings.len(), 11, "{warnings:#?}");
    assert_eq!(warnings[0], ("folders-unreadable.mts".to_string(), Some(8)));
    assert!(warned("s/moved/last.mjs").is_empty());
}

#[test]
fn a_test_behind_an_unreadable_folder_is_still_selected() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/unreadable-launch-plan"),
    );
    let root = root.to_str().unwrap();
    for (changed, test) in [
        ("launched.mjs", "direct.test.ts"),
        // Behind the launched script.
        ("lib.mjs", "direct.test.ts"),
        // A helper starts the file.
        ("helped.mjs", "helper.test.ts"),
        ("app/moved.mjs", "shell.test.ts"),
    ] {
        let args = ["plan", "--root", root, "--changed-file", changed];
        let plan = generate_plan(&Cli::parse_from(args).plan).unwrap();
        let [selected] = plan.selected_tests.as_slice() else {
            panic!("{changed}: {plan:#?}");
        };
        assert_eq!(selected.test_file, test, "{changed}");
        let via = &selected.reasons[0].via;
        assert!(via.contains(&"unreadable-launch".to_string()), "{via:?}");
        let guessed = plan.warnings.iter().filter(|warning| {
            warning.r#type == "unreadable-launch-folder"
                && warning.message.ends_with("guessed for this test plan")
        });
        // The warning names launches of changed files, not of their importers.
        let expected = usize::from(changed != "lib.mjs");
        assert_eq!(guessed.count(), expected, "{changed}: {:#?}", plan.warnings);
    }
}

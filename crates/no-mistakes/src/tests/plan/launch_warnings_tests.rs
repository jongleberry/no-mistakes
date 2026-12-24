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
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/ast-snippets/ts-process-spawn/launch-forms"),
    );
    let root = root.to_str().unwrap();
    let kind = crate::tests::unresolved_config::warning_type(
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
    assert_eq!(warnings.len(), 8, "{warnings:#?}");
    assert_eq!(warnings[0], ("folders-unreadable.mts".to_string(), Some(8)));
    assert!(warned("s/moved/last.mjs").is_empty());
}

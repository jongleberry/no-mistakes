use super::super::{symbol_args, symbols_json};
use super::{caller_files, dead_val, impact_val};
use crate::codebase::symbols::SymbolsMode;
use std::path::{Path, PathBuf};

fn fixture(rel: &str) -> PathBuf {
    no_mistakes_invocation::RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        &format!("../../fixtures/{rel}"),
    )
}

#[test]
fn rust_include_in_crate_with_build_script_matches_plain_twin() {
    let with_build = fixture("symbols/rust-include-build");
    let plain = fixture("symbols/rust-include-plain");

    let build_report = impact_val(&with_build, "src/seed.rs", "trace_seed");
    let plain_report = impact_val(&plain, "src/seed.rs", "trace_seed");
    assert_eq!(build_report, plain_report);
    assert_eq!(
        caller_files(&build_report["productionCallers"]),
        ["src/worker.rs"]
    );

    let unused_build = impact_val(&with_build, "src/seed.rs", "unused_seed");
    let unused_plain = impact_val(&plain, "src/seed.rs", "unused_seed");
    assert_eq!(unused_build, unused_plain);
    assert!(caller_files(&unused_build["productionCallers"]).is_empty());
}

#[test]
fn rust_build_script_unparseable_include_reports_parse_error_not_unread() {
    let expr = fixture("symbols/rust-include-build-expr");
    let mut args = symbol_args(&expr, "src/lib.rs");
    args.mode = SymbolsMode::SignatureImpact;
    args.symbol = Some("seed".to_string());
    let err = symbols_json(&args).unwrap_err().to_string();
    assert!(err.contains("build_body.rs"), "{err}");
    assert!(
        err.contains("could not parse Rust build script file"),
        "{err}"
    );
    assert!(!err.contains("could not read source file"), "{err}");

    let failure = fixture("rust-build-module-failure");
    let mut fail_args = symbol_args(&failure, "seed/src/lib.rs");
    fail_args.mode = SymbolsMode::SignatureImpact;
    fail_args.symbol = Some("Seed".to_string());
    let fail_err = symbols_json(&fail_args).unwrap_err().to_string();
    assert!(fail_err.contains("seed/broken.rs"), "{fail_err}");
    assert!(
        fail_err.contains("could not parse Rust build script file"),
        "{fail_err}"
    );
    assert!(
        !fail_err.contains("could not read source file"),
        "{fail_err}"
    );

    let dead = dead_val(&failure, "seed/src/lib.rs", &["Seed"]);
    assert_eq!(dead["partial"], true);
    let incomplete = dead["incompleteFiles"].as_array().unwrap();
    assert_eq!(incomplete[0]["file"], "seed/broken.rs");
    assert_eq!(incomplete[0]["reason"], "parse-error");
    assert_eq!(incomplete[1]["file"], "seed/build.rs");
    assert_eq!(incomplete[1]["reason"], "unread-include");
    assert_eq!(incomplete[2]["file"], "seed/missing.rs");
    assert_eq!(incomplete[2]["reason"], "unread-include");
}

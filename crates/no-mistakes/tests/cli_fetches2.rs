use super::cli_fetches::{fetches_cmd, fixture, run_ok};

#[test]
fn test_cli_target_duplicates_are_deduplicated() {
    let root = fixture("target-duplicates-are-deduplicated");
    let page = root.join("app/page.tsx");

    let mut cmd = fetches_cmd();
    cmd.arg("--root").arg(&root).arg(&page).arg(&page);
    let stdout = run_ok(&mut cmd);
    assert!(stdout.contains("- Total Routes: 1\n"), "{stdout}");
    assert!(stdout.contains("- Total API Calls: 1\n"), "{stdout}");
    assert_eq!(stdout.matches("### / (app/page.tsx)").count(), 1);
}

#[test]
fn test_cli_target_file_match_uses_wrapper_chain() {
    let root = fixture("target-file-match-uses-wrapper-chain");
    let layout = root.join("app/layout.tsx");

    let mut cmd = fetches_cmd();
    cmd.arg("--root").arg(&root).arg(&layout);
    let stdout = run_ok(&mut cmd);
    assert!(stdout.contains("/api/layout"), "{stdout}");
}

#[test]
fn test_cli_target_file_match_uses_wrapper_chain_via_import() {
    let root = fixture("target-file-match-uses-wrapper-chain-via-import");
    let target = root.join("app/dashboard/target.ts");

    let mut cmd = fetches_cmd();
    cmd.arg("--root").arg(&root).arg(&target);
    let stdout = run_ok(&mut cmd);
    assert!(stdout.contains("/api/layout"), "{stdout}");
}

#[test]
fn test_cli_target_file_match_skips_non_matching_wrapper_then_matches_outer() {
    // The inner layout deliberately omits the target; only the outer layout imports it.
    let root = fixture("target-file-match-skips-non-matching-wrapper-then-matches-outer");
    let target = root.join("app/target.ts");

    let mut cmd = fetches_cmd();
    cmd.arg("--root").arg(&root).arg(&target);
    let stdout = run_ok(&mut cmd);
    assert!(stdout.contains("/api/root"), "{stdout}");
}

#[test]
fn test_cli_includes_client_side_fetches() {
    let root = fixture("includes-client-side-fetches");

    let mut cmd = fetches_cmd();
    cmd.arg("--root").arg(&root);
    let stdout = run_ok(&mut cmd);
    assert!(
        stdout.contains("| GET | `/api/client` | client |"),
        "{stdout}"
    );
}

#[test]
fn test_cli_sorts_multiple_unsupported_fetches() {
    let root = fixture("sorts-multiple-unsupported-fetches");

    let mut cmd = fetches_cmd();
    cmd.arg("--root").arg(&root);
    let stdout = run_ok(&mut cmd);
    assert!(stdout.contains("## Unsupported (Dynamic)"), "{stdout}");
    assert!(stdout.contains("### / (app/page.tsx)"), "{stdout}");
    assert!(
        stdout.contains("### /about (app/about/page.tsx)"),
        "{stdout}"
    );
    // Route headings use their own order; inspect only the unsupported table.
    let (_, unsupported) = stdout.split_once("## Unsupported (Dynamic)").unwrap();
    let root_row = unsupported.find("| / | app/page.tsx |").unwrap();
    let about_row = unsupported.find("| /about | app/about/page.tsx |").unwrap();
    assert!(root_row < about_row, "{unsupported}");
}

#[test]
fn test_cli_includes_duplicates_and_unsupported_sections() {
    let root = fixture("includes-duplicates-and-unsupported-sections");

    let mut cmd = fetches_cmd();
    cmd.arg("--root").arg(&root);
    let stdout = run_ok(&mut cmd);
    assert!(stdout.contains("## Duplicates"), "{stdout}");
    assert!(stdout.contains("## Unsupported (Dynamic)"), "{stdout}");
}

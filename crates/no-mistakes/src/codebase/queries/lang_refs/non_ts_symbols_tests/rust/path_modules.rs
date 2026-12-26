use super::{caller_files, impact_val, root};

#[test]
fn rust_signature_follows_path_module_inside_a_mounted_file() {
    let fixture = no_mistakes_invocation::RepoPath::resolve_os_path(&root(), "orchid");
    let report = impact_val(&fixture, "src/shaded/root.rs", "water");
    assert_eq!(
        caller_files(&report["productionCallers"]),
        ["src/alternate.rs", "src/garden.rs"]
    );
}

#[test]
fn rust_signature_follows_inline_path_module_re_export() {
    let fixture = no_mistakes_invocation::RepoPath::resolve_os_path(&root(), "orchid");
    let report = impact_val(&fixture, "src/grove/inner/leaf.rs", "sprout");
    assert_eq!(
        caller_files(&report["productionCallers"]),
        ["src/grove.rs", "src/garden.rs"]
    );
}

#[test]
fn rust_signature_follows_path_module_re_export() {
    let fixture = no_mistakes_invocation::RepoPath::resolve_os_path(&root(), "orchid");
    let report = impact_val(&fixture, "src/bloom.rs", "bud");
    assert_eq!(
        caller_files(&report["productionCallers"]),
        ["src/lib.rs", "src/garden.rs"]
    );
    assert!(report["exports"].as_array().unwrap().iter().any(|row| {
        row["file"] == "src/lib.rs" && row["symbol"] == "flower" && row["line"] == 2
    }));
}

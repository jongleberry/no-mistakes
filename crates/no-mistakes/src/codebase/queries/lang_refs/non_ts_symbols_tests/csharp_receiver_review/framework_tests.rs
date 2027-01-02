use super::super::{caller_files, dead_row, dead_val};
use super::{definite, impact_val, possible};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    no_mistakes_invocation::RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/symbols/csharp-framework-receivers",
    )
}

#[test]
fn framework_receivers_do_not_call_unrelated_source_members() {
    let root = root();
    let target = "Shop/Unrelated.cs";
    let members = [
        "Join",
        "Combine",
        "NewGuid",
        "Parse",
        "TryParse",
        "Format",
        "Trim",
        "CompareTo",
        "ToString",
        "Name",
        "Length",
        "GetValueOrDefault",
        "Clone",
        "Shout",
        "DoubleIt",
        "Describe",
    ];
    let mut spurious = Vec::new();
    for name in members {
        let report = impact_val(&root, target, name);
        for group in ["productionCallers", "testCallers"] {
            for file in caller_files(&report[group]) {
                spurious.push(format!("{name} in {file}"));
            }
        }
    }
    assert!(spurious.is_empty(), "{spurious:#?}");
    let dead = dead_val(&root, target, &members);
    for name in members {
        assert_eq!(dead_row(&dead, name)["referenced"], false, "{name}: {dead}");
    }
}

#[test]
fn source_string_wins_only_where_visible() {
    let report = impact_val(&root(), "Shop/OwnString.cs", "Join");
    definite(&report, "Shop/LocalCalls.cs");
    assert_eq!(
        caller_files(&report["productionCallers"]),
        ["Shop/LocalCalls.cs"]
    );
}

#[test]
fn framework_receivers_keep_source_extension_callers() {
    let root = root();
    for member in ["Shout", "DoubleIt", "Describe"] {
        let report = impact_val(&root, "Shop/Extensions.cs", member);
        possible(&report, "Shop/ExtensionUse.cs");
    }
}

#[test]
fn source_system_declarations_win_over_framework_prefix() {
    let root = root();
    for (decl, caller) in [
        ("Shop/ShadowNsSystem.cs", "Shop/ShadowNsCaller.cs"),
        ("Shop/ShadowTypeSystem.cs", "Shop/ShadowTypeCaller.cs"),
        ("Shop/ShadowFieldSystem.cs", "Shop/ShadowFieldCaller.cs"),
        ("Shop/ShadowLocalSystem.cs", "Shop/ShadowLocalCaller.cs"),
    ] {
        let report = impact_val(&root, decl, "Combine");
        definite(&report, caller);
        assert_eq!(caller_files(&report["productionCallers"]), [caller]);
    }
    let unrelated = impact_val(&root, "Shop/Unrelated.cs", "Combine");
    assert!(
        caller_files(&unrelated["productionCallers"]).is_empty(),
        "{unrelated}"
    );
}

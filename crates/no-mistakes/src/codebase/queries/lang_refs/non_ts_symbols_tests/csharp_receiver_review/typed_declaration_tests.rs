use super::{absent, definite, impact_val};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    no_mistakes_invocation::RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/symbols/csharp-typed-bindings",
    )
}

#[test]
fn explicit_declarations_bind_the_receiver() {
    type Check = fn(&serde_json::Value, &str);
    let report = impact_val(&root(), "Shop/Jar.cs", "Message");
    for (syntax, check) in [
        ("FrameworkCatch", absent as Check),
        ("Parameter", definite),
        ("Local", definite),
        ("Field", definite),
        ("Property", definite),
        ("Foreach", definite),
        ("Pattern", definite),
        ("OutVariable", definite),
        ("Deconstruction", definite),
        ("Recursive", definite),
        ("From", definite),
        ("Join", definite),
        ("JoinSelect", definite),
        ("ParamsArray", definite),
        ("Indexer", definite),
        ("Extension", definite),
    ] {
        check(&report, &format!("Shop/{syntax}.cs"));
    }
}

#[test]
fn catch_and_range_variables_hide_fields_only_in_scope() {
    let report = impact_val(&root(), "Shop/Jar.cs", "Message");
    for syntax in ["AfterCatch", "AfterQuery", "AfterInto", "GroupJoin"] {
        definite(&report, &format!("Shop/{syntax}.cs"));
    }
}

#[test]
fn partial_fields_take_precedence_over_using_aliases() {
    let root = root();
    let jar = impact_val(&root, "Shop/Jar.cs", "Seal");
    let lid = impact_val(&root, "Shop/Lid.cs", "Seal");
    definite(&jar, "Shop/AliasOnly.cs");
    absent(&lid, "Shop/AliasOnly.cs");
    definite(&lid, "Shop/AliasUse.cs");
    absent(&jar, "Shop/AliasUse.cs");
}

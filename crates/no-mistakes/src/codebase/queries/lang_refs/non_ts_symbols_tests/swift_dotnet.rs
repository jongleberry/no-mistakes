use super::{
    call_val, caller_files, dead_row, dead_val, export_kind, export_names, impact_val, root,
    symbols_val,
};
use crate::codebase::symbols::ExportKindArg;

#[test]
fn swift_kinds_masked_strings_macro_lowercase_calls_and_impact() {
    let root = root();
    let file = "swift/Sources/App/Greeter.swift";
    let syms = symbols_val(&root, file, Vec::new());
    for (name, kind) in [
        ("Greeter", "struct"),
        ("GreeterClient", "class"),
        ("GreetingProtocol", "interface"),
        ("GreetingTone", "enum"),
        ("GreetingAlias", "type"),
        ("formatGreeting", "function"),
        ("defaultPrefix", "let"),
        ("currentTone", "var"),
        ("greetingMacro", "macro"),
    ] {
        assert_eq!(export_kind(&syms, name), kind, "{name}");
    }
    let macros = symbols_val(&root, file, vec![ExportKindArg::Macro]);
    assert_eq!(export_names(&macros), vec!["greetingMacro"]);

    let dead = dead_val(
        &root,
        file,
        &[
            "formatGreeting",
            "greetingMacro",
            "Greeter",
            "stringOnlySwiftFunc",
            "unusedSwiftFunc",
        ],
    );
    assert_eq!(dead_row(&dead, "formatGreeting")["referenced"], true);
    assert_eq!(dead_row(&dead, "greetingMacro")["referenced"], true);
    assert_eq!(dead_row(&dead, "Greeter")["referenced"], true);
    assert_eq!(dead_row(&dead, "stringOnlySwiftFunc")["referenced"], false);
    assert_eq!(dead_row(&dead, "unusedSwiftFunc")["referenced"], false);

    let impact = impact_val(&root, file, "formatGreeting");
    assert_eq!(
        caller_files(&impact["productionCallers"]),
        vec!["swift/Sources/App/Caller.swift"]
    );
    assert_eq!(
        caller_files(&impact["testCallers"]),
        vec!["swift/Tests/AppTests/GreeterTests.swift"]
    );
    assert_eq!(
        caller_files(&impact["suggestedTests"]),
        vec!["swift/Tests/AppTests/GreeterTests.swift"]
    );
}

#[test]
fn dotnet_kinds_members_private_exclusion_string_mask_and_impact() {
    let root = root();
    let file = "dotnet/App/Greeter.cs";
    let syms = symbols_val(&root, file, Vec::new());
    for (name, kind) in [
        ("Greeter", "class"),
        ("GreetingBadge", "struct"),
        ("IGreetingService", "interface"),
        ("GreetingMode", "enum"),
        ("GreetingFormatter", "delegate"),
        ("DefaultGreeting", "const"),
        ("GreetingPrefix", "property"),
        ("Items", "property"),
        ("FormatGreeting", "function"),
        ("FetchPairAsync", "function"),
        ("UnusedMethod", "function"),
    ] {
        assert_eq!(export_kind(&syms, name), kind, "{name}");
    }
    assert!(!export_names(&syms).contains(&"PrivateHelper"));
    let delegates = symbols_val(&root, file, vec![ExportKindArg::Delegate]);
    assert_eq!(export_names(&delegates), vec!["GreetingFormatter"]);

    let dead = dead_val(
        &root,
        file,
        &["FormatGreeting", "Items", "FetchPairAsync", "UnusedMethod"],
    );
    assert_eq!(dead_row(&dead, "FormatGreeting")["referenced"], true);
    assert_eq!(dead_row(&dead, "Items")["referenced"], true);
    assert_eq!(dead_row(&dead, "FetchPairAsync")["referenced"], true);
    assert_eq!(dead_row(&dead, "UnusedMethod")["referenced"], false);

    let pair_impact = impact_val(&root, file, "FetchPairAsync");
    assert_eq!(
        caller_files(&pair_impact["productionCallers"]),
        vec!["dotnet/App/Caller.cs"]
    );

    let impact = impact_val(&root, file, "FormatGreeting");
    assert_eq!(
        caller_files(&impact["productionCallers"]),
        vec!["dotnet/App/Caller.cs"]
    );
    assert_eq!(
        caller_files(&impact["testCallers"]),
        vec!["dotnet/App.Tests/GreeterTests.cs"]
    );
    assert_eq!(
        caller_files(&impact["suggestedTests"]),
        vec!["dotnet/App.Tests/GreeterTests.cs"]
    );

    let a_dead = dead_val(&root, "dotnet/App/RunnerA.cs", &["Run"]);
    assert_eq!(dead_row(&a_dead, "Run")["referenced"], false);
    assert_eq!(dead_row(&a_dead, "Run")["importerCount"], 0);
    assert!(call_val(&root, "dotnet/App/RunnerA.cs", "Run")["callSites"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(
        caller_files(&impact_val(&root, "dotnet/App/RunnerA.cs", "Run")["productionCallers"])
            .is_empty()
    );

    let b_dead = dead_val(&root, "dotnet/App/RunnerB.cs", &["Run"]);
    assert_eq!(dead_row(&b_dead, "Run")["referenced"], true);
    assert_eq!(dead_row(&b_dead, "Run")["importerCount"], 1);
    assert_eq!(
        caller_files(&call_val(&root, "dotnet/App/RunnerB.cs", "Run")["callSites"]),
        vec!["dotnet/App/RunnerCaller.cs"]
    );
    assert_eq!(
        caller_files(&impact_val(&root, "dotnet/App/RunnerB.cs", "Run")["productionCallers"]),
        vec!["dotnet/App/RunnerCaller.cs"]
    );
}

#[test]
fn dotnet_interface_visibility_and_partial_this_owner() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/dotnet-members",
    );
    let file = "dotnet/App/Signal.cs";
    let symbols = symbols_val(&root, file, Vec::new());
    let names = export_names(&symbols);
    assert!(names.contains(&"Pulse"));
    assert!(names.contains(&"Level"));
    for hidden in ["Reset", "Offset", "Hidden"] {
        assert!(!names.contains(&hidden), "{hidden}");
    }

    let dead = dead_val(&root, file, &["Flash", "Blink"]);
    assert_eq!(dead_row(&dead, "Flash")["referenced"], true);
    assert_eq!(dead_row(&dead, "Blink")["referenced"], false);
    assert_eq!(
        caller_files(&call_val(&root, file, "Flash")["callSites"]),
        vec!["dotnet/App/SignalCaller.cs"]
    );
}

#[test]
fn sibling_library_and_distinct_kinds() {
    let root = root();
    let file = "swift/Sources/Orbit/Orbit.swift";
    for (kind, line) in [(ExportKindArg::Function, 3), (ExportKindArg::Var, 6)] {
        let report = symbols_val(&root, file, vec![kind]);
        let rows = report["files"][0]["exports"].as_array().unwrap();
        assert_eq!(
            rows.iter().find(|r| r["name"] == "status").unwrap()["line"],
            line
        );
    }
    assert_eq!(
        dead_row(&dead_val(&root, file, &[]), "formatGreeting")["referenced"],
        false
    );
}

#[test]
fn implicit_interface_and_lowercase_member_calls_exclude_raw_examples() {
    let root = root();
    let file = "dotnet/App/Lamp.cs";
    let syms = symbols_val(&root, file, vec![]);
    assert_eq!(export_kind(&syms, "brightness"), "property");
    assert!(!export_names(&syms).contains(&"hide"));
    let report = dead_val(&root, file, &[]);
    assert_eq!(dead_row(&report, "Quoted")["referenced"], false);
    for name in
        "sample bulb forInside foreachInside usingInside catchInside tupleInside".split_whitespace()
    {
        assert_eq!(dead_row(&report, name)["referenced"], false, "{name}");
    }
    for name in "shine gleam glow event forAfter foreachAfter usingAfter catchAfter tupleAfter"
        .split_whitespace()
    {
        assert_eq!(
            caller_files(&impact_val(&root, file, name)["productionCallers"]),
            vec!["dotnet/App/Beam.cs"],
            "{name}"
        );
    }
}

#[test]
fn native_receiver_impact_keeps_generic_partial_factory_and_extension_uses() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/symbols/native-receivers",
    );
    let stamp = impact_val(&root, "Kiln/IClay.cs", "Stamp");
    let callers = &stamp["productionCallers"];
    assert_eq!(caller_files(callers), ["Kiln/Tray.cs", "Kiln/Turn.cs"]);
    assert!(callers[0].get("possible").is_none());
    assert_eq!(callers[1]["possible"], true);
    let dry = impact_val(&root, "Kiln/IClay.cs", "Dry");
    assert_eq!(
        caller_files(&dry["productionCallers"]),
        ["Kiln/Rack.cs", "Kiln/Tray.cs"]
    );
    assert_eq!(dry["productionCallers"][0]["possible"], true);
    assert_eq!(dry["warnings"][0]["type"], "inferred-receiver");
    let slip = impact_val(&root, "Kiln/Slip.cs", "Dry");
    assert!(caller_files(&slip["productionCallers"]).is_empty());
    let pressure = impact_val(&root, "Forge/Sources/Forge/Bellows.swift", "pressure");
    assert_eq!(
        caller_files(&pressure["productionCallers"]),
        ["Forge/Sources/Forge/Pump.swift"]
    );
    assert_eq!(pressure["productionCallers"][0]["possible"], true);
    assert_eq!(pressure["warnings"][0]["type"], "implicit-self");
    assert_eq!(pressure["warnings"][1]["type"], "ambiguous-member");
    let gauge = impact_val(&root, "Forge/Sources/Forge/Gauge.swift", "pressure");
    assert!(caller_files(&gauge["productionCallers"]).is_empty());
}

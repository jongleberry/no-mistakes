use super::parse;
use no_mistakes::cli::Format;
use no_mistakes::codebase::queries::dead_exports::{run_json as dead_json, DeadExportsArgs};
use serde_json::json;
use std::path::PathBuf;

#[test]
fn native_receiver_dead_exports_match_cli_napi_and_analyze_project() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/retained-exports/native-receiver-uses",
    );
    let root_str = root.display().to_string();
    for file in [
        "SwiftPkg/Sources/Core/Lantern.swift",
        "SwiftPkg/Sources/Core/Unrelated.swift",
        "SwiftPkg/Sources/Core/PrivateOverlap.swift",
        "SwiftPkg/Sources/Core/LocalLantern.swift",
        "SwiftPkg/Sources/Core/DupA.swift",
        "Main/Service.cs",
        "Main/PlainService.cs",
        "Main/UnrelatedTarget.cs",
        "Main/Outer.cs",
        "Main/Outer.Inner.cs",
        "Main/AmbiguousOne.cs",
    ] {
        let cli = parse(
            dead_json(DeadExportsArgs {
                file: PathBuf::from(file),
                names: Vec::new(),
                root: Some(root.clone()),
                tsconfig: None,
                format: Some(Format::Json),
                json: true,
            })
            .unwrap(),
        );
        let napi = parse(
            crate::queries::dead_exports_json_impl(json!({
                "root": &root_str,
                "file": file,
            }))
            .unwrap(),
        );
        let batch = parse(
            crate::analyze_project::analyze_project_json_impl(json!({
                "root": &root_str,
                "reports": [{ "type": "deadExports", "file": file }],
            }))
            .unwrap(),
        )["reports"][0]["result"]
            .clone();
        assert_eq!(cli, napi, "{file} cli vs napi");
        assert_eq!(cli, batch, "{file} cli vs analyzeProject");
    }
}

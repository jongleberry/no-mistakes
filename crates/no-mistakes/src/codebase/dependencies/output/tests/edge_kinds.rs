#[test]
fn edge_kind_str_all_variants() {
    assert_eq!(EdgeKind::Call.as_str(), "call");
    assert_eq!(EdgeKind::AssertionOwner.as_str(), "assertion-owner");
    assert_eq!(EdgeKind::Extends.as_str(), "extends");
    for (kind, name) in [
        (EdgeKind::SymbolImport, "symbol-import"),
        (EdgeKind::SymbolReexport, "symbol-reexport"),
        (EdgeKind::SymbolImportUnknown, "symbol-import-unknown"),
        (EdgeKind::SymbolTypeImport, "symbol-type-import"),
        (EdgeKind::SymbolTypeReexport, "symbol-type-reexport"),
    ] {
        assert_eq!(kind.as_str(), name);
        assert_eq!(serde_json::to_value(kind).unwrap(), name);
    }
    assert_eq!(EdgeKind::Import.as_str(), "import");
    assert_eq!(EdgeKind::TypeImport.as_str(), "type-import");
    assert_eq!(EdgeKind::DynamicImport.as_str(), "dynamic-import");
    assert_eq!(
        EdgeKind::ConditionalDynamicImport.as_str(),
        "conditional-dynamic-import"
    );
    assert_eq!(EdgeKind::Require.as_str(), "require");
    assert_eq!(EdgeKind::ConditionalRequire.as_str(), "conditional-require");
    assert_eq!(EdgeKind::RequireResolve.as_str(), "require-resolve");
    assert_eq!(EdgeKind::TestOf.as_str(), "test");
    assert_eq!(EdgeKind::PlaywrightProjectDependency.as_str(), "playwright-project-dependency");
    assert_eq!(
        EdgeKind::VitestSetup(crate::codebase::dependencies::graph::VitestSetupField::SetupFiles,)
            .as_str(),
        "vitest-setup"
    );
    assert_eq!(EdgeKind::RouteRef.as_str(), "route");
    assert_eq!(EdgeKind::QueueEnqueue.as_str(), "queue-enqueue");
    assert_eq!(EdgeKind::QueueWorker.as_str(), "queue-worker");
    assert_eq!(EdgeKind::TrpcCall.as_str(), "trpc-call");
    assert_eq!(EdgeKind::TrpcProcedure.as_str(), "trpc-procedure");
    assert_eq!(EdgeKind::RouteTest.as_str(), "route-test");
    assert_eq!(EdgeKind::Layout.as_str(), "layout");
    assert_eq!(EdgeKind::MarkdownLink.as_str(), "md");
    assert_eq!(EdgeKind::WorkspaceImport.as_str(), "workspace");
    assert_eq!(
        EdgeKind::WorkspaceTypeImport.as_str(),
        "workspace-type-import"
    );
    assert_eq!(EdgeKind::EmittedOutput.as_str(), "emitted-output");
    assert_eq!(EdgeKind::PackageDependency.as_str(), "package");
    assert_eq!(EdgeKind::CiInvocation.as_str(), "ci");
    assert_eq!(EdgeKind::HttpCall.as_str(), "http");
    assert_eq!(EdgeKind::ProcessSpawn.as_str(), "process");
    assert_eq!(EdgeKind::AssetImport.as_str(), "asset");
    assert_eq!(EdgeKind::GeneratedSource.as_str(), "generated-source");
    assert_eq!(
        EdgeKind::AngularFileReplacement.as_str(),
        "angular-file-replacement"
    );
    assert_eq!(EdgeKind::ReactRender.as_str(), "react-render");
    assert_eq!(EdgeKind::Selector.as_str(), "selector");
    assert_eq!(EdgeKind::SwiftImport.as_str(), "swift-import");
    assert_eq!(EdgeKind::SwiftReference.as_str(), "swift-ref");
    assert_eq!(EdgeKind::SwiftPackageDependency.as_str(), "swift-package");
    assert_eq!(EdgeKind::ElixirImport.as_str(), "elixir-import");
    assert_eq!(EdgeKind::ElixirReference.as_str(), "elixir-ref");
}

#[test]
fn serialized_edge_kinds_are_documented() {
    let docs = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/graph-edges.md"),
    )
    .unwrap();
    let supported = docs
        .split("## Supported Edges")
        .nth(1)
        .and_then(|rest| rest.split("\n## ").next())
        .expect("docs/graph-edges.md needs a Supported Edges section");
    for kind in [
        EdgeKind::Call,
        EdgeKind::AssertionOwner,
        EdgeKind::Extends,
        EdgeKind::SymbolImport,
        EdgeKind::SymbolReexport,
        EdgeKind::SymbolImportUnknown,
        EdgeKind::SymbolTypeImport,
        EdgeKind::SymbolTypeReexport,
        EdgeKind::Import,
        EdgeKind::TypeImport,
        EdgeKind::DynamicImport,
        EdgeKind::ConditionalDynamicImport,
        EdgeKind::RouteImport,
        EdgeKind::Require,
        EdgeKind::ConditionalRequire,
        EdgeKind::RequireResolve,
        EdgeKind::TestOf,
        EdgeKind::PlaywrightProjectDependency,
        EdgeKind::VitestSetup(crate::codebase::dependencies::graph::VitestSetupField::SetupFiles),
        EdgeKind::VitestSetup(crate::codebase::dependencies::graph::VitestSetupField::GlobalSetup),
        EdgeKind::RouteRef,
        EdgeKind::QueueEnqueue,
        EdgeKind::QueueWorker,
        EdgeKind::RouteTest,
        EdgeKind::Layout,
        EdgeKind::MarkdownLink,
        EdgeKind::WorkspaceImport,
        EdgeKind::WorkspaceTypeImport,
        EdgeKind::EmittedOutput,
        EdgeKind::PackageDependency,
        EdgeKind::CiInvocation,
        EdgeKind::HttpCall,
        EdgeKind::ProcessSpawn,
        EdgeKind::UnreadableLaunch,
        EdgeKind::AssetImport,
        EdgeKind::Resource,
        EdgeKind::GeneratedSource,
        EdgeKind::AngularFileReplacement,
        EdgeKind::ReactRender,
        EdgeKind::Selector,
        EdgeKind::DotnetUsing,
        EdgeKind::DotnetReference,
        EdgeKind::DotnetProjectDependency,
        EdgeKind::SwiftImport,
        EdgeKind::SwiftReference,
        EdgeKind::SwiftPackageDependency,
        EdgeKind::TerraformReference,
        EdgeKind::TerraformModuleRef,
        EdgeKind::TerraformOutputRef,
        EdgeKind::PythonImport,
        EdgeKind::PythonReference,
        EdgeKind::GoImport,
        EdgeKind::GoReference,
        EdgeKind::GoImplements,
        EdgeKind::RustUse,
        EdgeKind::RustMod,
        EdgeKind::RustReexport,
        EdgeKind::RustPackage,
        EdgeKind::RubyRequire,
        EdgeKind::RubyReference,
        EdgeKind::PhpUse,
        EdgeKind::PhpReference,
        EdgeKind::PhpPackage,
        EdgeKind::JavaImport,
        EdgeKind::JavaReference,
        EdgeKind::KotlinImport,
        EdgeKind::KotlinReference,
        EdgeKind::ElixirImport,
        EdgeKind::ElixirReference,
        EdgeKind::DartImport,
        EdgeKind::DartReference,
        EdgeKind::TrpcCall,
        EdgeKind::TrpcProcedure,
        EdgeKind::WorkflowJob,
        EdgeKind::WorkflowStep,
        EdgeKind::WorkflowNeeds,
        EdgeKind::WorkflowUses,
        EdgeKind::WorkflowRun,
        EdgeKind::WorkflowArtifact,
    ] {
        // Keep this list exhaustive so a new variant forces a documentation decision.
        match kind {
            EdgeKind::Call
            | EdgeKind::AssertionOwner
            | EdgeKind::Extends
            | EdgeKind::SymbolImport
            | EdgeKind::SymbolReexport
            | EdgeKind::SymbolImportUnknown
            | EdgeKind::SymbolTypeImport
            | EdgeKind::SymbolTypeReexport
            | EdgeKind::Import
            | EdgeKind::TypeImport
            | EdgeKind::DynamicImport
            | EdgeKind::ConditionalDynamicImport
            | EdgeKind::RouteImport
            | EdgeKind::Require
            | EdgeKind::ConditionalRequire
            | EdgeKind::RequireResolve
            | EdgeKind::TestOf
            | EdgeKind::PlaywrightProjectDependency
            | EdgeKind::VitestSetup(_)
            | EdgeKind::RouteRef
            | EdgeKind::QueueEnqueue
            | EdgeKind::QueueWorker
            | EdgeKind::RouteTest
            | EdgeKind::Layout
            | EdgeKind::MarkdownLink
            | EdgeKind::WorkspaceImport
            | EdgeKind::WorkspaceTypeImport
            | EdgeKind::EmittedOutput
            | EdgeKind::PackageDependency
            | EdgeKind::CiInvocation
            | EdgeKind::HttpCall
            | EdgeKind::ProcessSpawn
            | EdgeKind::UnreadableLaunch
            | EdgeKind::AssetImport
            | EdgeKind::Resource
            | EdgeKind::GeneratedSource
            | EdgeKind::AngularFileReplacement
            | EdgeKind::ReactRender
            | EdgeKind::Selector
            | EdgeKind::DotnetUsing
            | EdgeKind::DotnetReference
            | EdgeKind::DotnetProjectDependency
            | EdgeKind::SwiftImport
            | EdgeKind::SwiftReference
            | EdgeKind::SwiftPackageDependency
            | EdgeKind::TerraformReference
            | EdgeKind::TerraformModuleRef
            | EdgeKind::TerraformOutputRef
            | EdgeKind::PythonImport
            | EdgeKind::PythonReference
            | EdgeKind::GoImport
            | EdgeKind::GoReference
            | EdgeKind::GoImplements
            | EdgeKind::RustUse
            | EdgeKind::RustMod
            | EdgeKind::RustReexport
            | EdgeKind::RustPackage
            | EdgeKind::RubyRequire
            | EdgeKind::RubyReference
            | EdgeKind::PhpUse
            | EdgeKind::PhpReference
            | EdgeKind::PhpPackage
            | EdgeKind::JavaImport
            | EdgeKind::JavaReference
            | EdgeKind::KotlinImport
            | EdgeKind::KotlinReference
            | EdgeKind::ElixirImport
            | EdgeKind::ElixirReference
            | EdgeKind::DartImport
            | EdgeKind::DartReference
            | EdgeKind::TrpcCall
            | EdgeKind::TrpcProcedure
            | EdgeKind::WorkflowJob
            | EdgeKind::WorkflowStep
            | EdgeKind::WorkflowNeeds
            | EdgeKind::WorkflowUses
            | EdgeKind::WorkflowRun
            | EdgeKind::WorkflowArtifact => {}
        }
        let serialized = kind.as_str();
        let row = format!("| `{serialized}`");
        if matches!(
            kind,
            EdgeKind::SymbolImport
                | EdgeKind::SymbolReexport
                | EdgeKind::SymbolImportUnknown
                | EdgeKind::SymbolTypeImport
                | EdgeKind::SymbolTypeReexport
        ) {
            assert!(
                docs.contains(&row),
                "docs/graph-edges.md must document `{serialized}`"
            );
        } else {
            assert!(
                supported.contains(&row),
                "docs/graph-edges.md Supported Edges must list `{serialized}`"
            );
        }
    }
}

#[test]
fn json_file_roles_omitted_when_empty_and_ordered_when_present() {
    use crate::codebase::dependencies::graph::ImportRoles;
    let root = p("/root");
    let entries = vec![
        NodeEntry {
            node: NodeId::file(p("/root/src/none.ts")),
            depth: 1,
            via: vec![EdgeKind::AssetImport],
            roles: ImportRoles::EMPTY,
            uncertain: false,
        },
        NodeEntry {
            node: NodeId::file(p("/root/src/compiler.d.ts")),
            depth: 1,
            via: vec![EdgeKind::Import, EdgeKind::WorkspaceImport],
            roles: ImportRoles::COMPILER,
            uncertain: false,
        },
        NodeEntry {
            node: NodeId::file(p("/root/src/runtime.js")),
            depth: 1,
            via: vec![EdgeKind::Import, EdgeKind::WorkspaceImport],
            roles: ImportRoles::RUNTIME,
            uncertain: false,
        },
        NodeEntry {
            node: NodeId::file(p("/root/src/both.ts")),
            depth: 1,
            via: vec![EdgeKind::Import],
            roles: ImportRoles::BOTH,
            uncertain: false,
        },
    ];
    let v = json_value(&["src/a.ts".to_string()], &entries, &root);
    let files = v["files"].as_array().unwrap();
    assert!(files[0].get("roles").is_none());
    assert_eq!(files[1]["roles"], serde_json::json!(["compiler"]));
    assert_eq!(files[2]["roles"], serde_json::json!(["runtime"]));
    assert_eq!(
        files[3]["roles"],
        serde_json::json!(["compiler", "runtime"])
    );
}

pub fn impact_reason_label(edge: EdgeKind) -> &'static str {
    match edge {
        EdgeKind::SymbolImport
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
        | EdgeKind::WorkspaceImport
        | EdgeKind::WorkspaceTypeImport => "dependency",
        EdgeKind::PackageDependency => "package-json dependency",
        EdgeKind::RouteRef | EdgeKind::RouteTest => "route",
        EdgeKind::QueueEnqueue | EdgeKind::QueueWorker => "queue",
        EdgeKind::SwiftImport | EdgeKind::SwiftReference => "swift",
        EdgeKind::SwiftPackageDependency => "swift package dependency",
        EdgeKind::DotnetUsing | EdgeKind::DotnetReference => "dotnet",
        EdgeKind::DotnetProjectDependency => "dotnet project dependency",
        EdgeKind::PythonImport | EdgeKind::PythonReference => "python",
        EdgeKind::GoImport | EdgeKind::GoReference | EdgeKind::GoImplements => "go",
        EdgeKind::RustUse
        | EdgeKind::RustMod
        | EdgeKind::RustReexport
        | EdgeKind::RustPackage => "rust",
        EdgeKind::RubyRequire | EdgeKind::RubyReference => "ruby",
        EdgeKind::PhpUse | EdgeKind::PhpReference | EdgeKind::PhpPackage => "php",
        EdgeKind::JavaImport | EdgeKind::JavaReference => "java",
        EdgeKind::KotlinImport | EdgeKind::KotlinReference => "kotlin",
        EdgeKind::ElixirImport | EdgeKind::ElixirReference => "elixir",
        EdgeKind::DartImport | EdgeKind::DartReference => "dart",
        EdgeKind::TrpcCall | EdgeKind::TrpcProcedure => "trpc",
        // These labels already have their canonical graph spelling.
        EdgeKind::Layout
        | EdgeKind::EmittedOutput
        | EdgeKind::TestOf
        | EdgeKind::VitestSetup(_)
        | EdgeKind::PlaywrightProjectDependency
        | EdgeKind::MarkdownLink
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
        | EdgeKind::TerraformReference
        | EdgeKind::TerraformModuleRef
        | EdgeKind::TerraformOutputRef
        | EdgeKind::Call
        | EdgeKind::AssertionOwner
        | EdgeKind::Extends
        | EdgeKind::WorkflowJob
        | EdgeKind::WorkflowStep
        | EdgeKind::WorkflowNeeds
        | EdgeKind::WorkflowUses
        | EdgeKind::WorkflowRun
        | EdgeKind::WorkflowArtifact => edge.as_str(),
    }
}

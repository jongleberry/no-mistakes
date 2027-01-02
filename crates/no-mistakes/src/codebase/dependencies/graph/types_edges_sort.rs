use super::{EdgeKind, VitestSetupField};

pub(super) const fn key(kind: EdgeKind) -> (u8, u8) {
    match kind {
        EdgeKind::PlaywrightProjectDependency => (70, 0),
        EdgeKind::SymbolImport => (65, 0),
        EdgeKind::SymbolReexport => (66, 0),
        EdgeKind::SymbolImportUnknown => (67, 0),
        EdgeKind::SymbolTypeImport => (68, 0),
        EdgeKind::SymbolTypeReexport => (69, 0),
        EdgeKind::Call
        | EdgeKind::AssertionOwner
        | EdgeKind::Extends
        | EdgeKind::Import
        | EdgeKind::TypeImport
        | EdgeKind::DynamicImport
        | EdgeKind::ConditionalDynamicImport
        | EdgeKind::RouteImport
        | EdgeKind::Require
        | EdgeKind::ConditionalRequire
        | EdgeKind::RequireResolve
        | EdgeKind::TestOf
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
        | EdgeKind::CiInvocation => core(kind),
        EdgeKind::HttpCall
        | EdgeKind::ProcessSpawn
        | EdgeKind::UnreadableLaunch
        | EdgeKind::AssetImport
        | EdgeKind::Resource
        | EdgeKind::GeneratedSource
        | EdgeKind::AngularFileReplacement
        | EdgeKind::ReactRender
        | EdgeKind::Selector => runtime(kind),
        EdgeKind::SwiftImport
        | EdgeKind::SwiftReference
        | EdgeKind::SwiftPackageDependency
        | EdgeKind::DotnetUsing
        | EdgeKind::DotnetReference
        | EdgeKind::DotnetProjectDependency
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
        | EdgeKind::DartReference => language(kind),
        EdgeKind::WorkflowJob
        | EdgeKind::WorkflowStep
        | EdgeKind::WorkflowNeeds
        | EdgeKind::WorkflowUses
        | EdgeKind::WorkflowRun
        | EdgeKind::WorkflowArtifact
        | EdgeKind::VitestSetup(_) => workflow(kind),
        EdgeKind::TrpcCall | EdgeKind::TrpcProcedure => core(kind),
    }
}

const fn core(kind: EdgeKind) -> (u8, u8) {
    match kind {
        EdgeKind::Call => (60, 0),
        EdgeKind::AssertionOwner => (64, 0),
        EdgeKind::Extends => (61, 0),
        EdgeKind::Import => (0, 0),
        EdgeKind::TypeImport => (1, 0),
        EdgeKind::DynamicImport => (2, 0),
        EdgeKind::ConditionalDynamicImport => (2, 1),
        EdgeKind::RouteImport => (3, 0),
        EdgeKind::Require => (4, 0),
        EdgeKind::ConditionalRequire => (4, 1),
        EdgeKind::TestOf => (5, 0),
        EdgeKind::RouteRef => (6, 0),
        EdgeKind::QueueEnqueue => (7, 0),
        EdgeKind::QueueWorker => (8, 0),
        EdgeKind::RouteTest => (9, 0),
        EdgeKind::Layout => (10, 0),
        EdgeKind::MarkdownLink => (11, 0),
        EdgeKind::WorkspaceImport => (12, 0),
        EdgeKind::EmittedOutput => (12, 1),
        EdgeKind::PackageDependency => (13, 0),
        EdgeKind::CiInvocation => (14, 0),
        EdgeKind::RequireResolve => (37, 0),
        EdgeKind::WorkspaceTypeImport => (38, 0),
        EdgeKind::TrpcCall => (50, 0),
        EdgeKind::TrpcProcedure => (51, 0),
        _ => panic!("core edge group is exhaustive"),
    }
}

const fn runtime(kind: EdgeKind) -> (u8, u8) {
    match kind {
        EdgeKind::HttpCall => (15, 0),
        EdgeKind::ProcessSpawn => (16, 0),
        // After the links that were read, so a path through one is preferred.
        EdgeKind::UnreadableLaunch => (16, 1),
        EdgeKind::AssetImport => (17, 0),
        EdgeKind::Resource => (18, 0),
        EdgeKind::GeneratedSource => (18, 1),
        EdgeKind::AngularFileReplacement => (18, 2),
        EdgeKind::ReactRender => (19, 0),
        EdgeKind::Selector => (20, 0),
        _ => panic!("runtime edge group is exhaustive"),
    }
}

const fn language(kind: EdgeKind) -> (u8, u8) {
    match kind {
        EdgeKind::SwiftImport => (21, 0),
        EdgeKind::SwiftReference => (22, 0),
        EdgeKind::SwiftPackageDependency => (23, 0),
        EdgeKind::DotnetUsing => (24, 0),
        EdgeKind::DotnetReference => (25, 0),
        EdgeKind::DotnetProjectDependency => (26, 0),
        EdgeKind::TerraformReference => (27, 0),
        EdgeKind::TerraformModuleRef => (28, 0),
        EdgeKind::TerraformOutputRef => (29, 0),
        EdgeKind::PythonImport => (39, 0),
        EdgeKind::PythonReference => (40, 0),
        EdgeKind::GoImport => (41, 0),
        EdgeKind::GoReference => (42, 0),
        EdgeKind::GoImplements => (42, 1),
        EdgeKind::RustUse => (43, 0),
        // A re-export link sorts right after the module link.
        EdgeKind::RustMod | EdgeKind::RustReexport => {
            (44, matches!(kind, EdgeKind::RustReexport) as u8)
        }
        EdgeKind::RustPackage => (45, 0),
        EdgeKind::RubyRequire => (46, 0),
        EdgeKind::RubyReference => (47, 0),
        EdgeKind::PhpUse | EdgeKind::PhpReference => {
            (48, matches!(kind, EdgeKind::PhpReference) as u8)
        }
        EdgeKind::PhpPackage => (49, 0),
        EdgeKind::JavaImport => (52, 0),
        EdgeKind::JavaReference => (53, 0),
        EdgeKind::KotlinImport => (54, 0),
        EdgeKind::KotlinReference => (55, 0),
        EdgeKind::ElixirImport => (56, 0),
        EdgeKind::ElixirReference => (57, 0),
        EdgeKind::DartImport => (58, 0),
        EdgeKind::DartReference => (59, 0),
        _ => panic!("language edge group is exhaustive"),
    }
}

const fn workflow(kind: EdgeKind) -> (u8, u8) {
    match kind {
        EdgeKind::WorkflowJob => (30, 0),
        EdgeKind::WorkflowStep => (31, 0),
        EdgeKind::WorkflowNeeds => (32, 0),
        EdgeKind::WorkflowUses => (33, 0),
        EdgeKind::WorkflowRun => (34, 0),
        EdgeKind::WorkflowArtifact => (35, 0),
        EdgeKind::VitestSetup(VitestSetupField::SetupFiles) => (36, 0),
        EdgeKind::VitestSetup(VitestSetupField::GlobalSetup) => (36, 1),
        EdgeKind::VitestSetup(VitestSetupField::SetupFilesAfterEnv) => (36, 2),
        EdgeKind::VitestSetup(VitestSetupField::Runner) => (36, 4),
        EdgeKind::VitestSetup(VitestSetupField::Environment) => (36, 5),
        EdgeKind::VitestSetup(VitestSetupField::SnapshotEnvironment) => (36, 6),
        EdgeKind::VitestSetup(VitestSetupField::PoolOptionsWorkers) => (36, 7),
        EdgeKind::VitestSetup(VitestSetupField::CloudflareTest) => (36, 8),
        EdgeKind::VitestSetup(VitestSetupField::GlobalTeardown) => (36, 3),
        _ => panic!("workflow edge group is exhaustive"),
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "types_edges_sort/tests.rs"]
mod tests;

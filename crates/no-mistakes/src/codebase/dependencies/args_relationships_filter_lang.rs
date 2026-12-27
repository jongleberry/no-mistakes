fn language_relationship_edges(relationship: &RelationshipArg) -> Option<&'static [EdgeKind]> {
    Some(match relationship {
        RelationshipArg::Python => &[EdgeKind::PythonImport, EdgeKind::PythonReference],
        RelationshipArg::Go => &[
            EdgeKind::GoImport,
            EdgeKind::GoReference,
            EdgeKind::GoImplements,
        ],
        RelationshipArg::Rust => &[
            EdgeKind::RustUse,
            EdgeKind::RustMod,
            EdgeKind::RustReexport,
            EdgeKind::RustPackage,
        ],
        RelationshipArg::Ruby => &[EdgeKind::RubyRequire, EdgeKind::RubyReference],
        RelationshipArg::Php => &[EdgeKind::PhpUse, EdgeKind::PhpReference, EdgeKind::PhpPackage],
        RelationshipArg::Java => &[EdgeKind::JavaImport, EdgeKind::JavaReference],
        RelationshipArg::Kotlin => &[EdgeKind::KotlinImport, EdgeKind::KotlinReference],
        RelationshipArg::Elixir => &[EdgeKind::ElixirImport, EdgeKind::ElixirReference],
        RelationshipArg::Dart => &[EdgeKind::DartImport, EdgeKind::DartReference],
        RelationshipArg::Dotnet => &[
            EdgeKind::DotnetUsing,
            EdgeKind::DotnetReference,
            EdgeKind::DotnetProjectDependency,
        ],
        RelationshipArg::Swift => &[
            EdgeKind::SwiftImport,
            EdgeKind::SwiftReference,
            EdgeKind::SwiftPackageDependency,
        ],
        RelationshipArg::Terraform => &[
            EdgeKind::TerraformReference,
            EdgeKind::TerraformModuleRef,
            EdgeKind::TerraformOutputRef,
        ],
        _ => return None,
    })
}

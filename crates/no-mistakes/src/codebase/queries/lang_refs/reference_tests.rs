use crate::codebase::dependencies::graph::{EdgeKind, ReferenceFacts};
use crate::codebase::dotnet::{DotnetFactMap, DotnetFileFacts};
use crate::codebase::lang_frontends::{LangFactMap, LangFileFacts};
use crate::codebase::swift::{SwiftFactMap, SwiftFileFacts};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn references(facts: ReferenceFacts<'_>, declaration: &Path) -> BTreeSet<PathBuf> {
    let linked = facts
        .linked_sources_map(&facts.undecided_sources(), None)
        .remove(declaration)
        .unwrap_or_default();
    facts.reference_files(
        declaration,
        "Greeter",
        &linked,
        &mut Default::default(),
        None,
    )
}

#[test]
fn reference_queries_stop_when_the_declaration_is_not_linked() {
    let declaration = PathBuf::from("decl.py");
    let mut lang = LangFactMap::default();
    assert!(references(
        ReferenceFacts::Lang(&lang, EdgeKind::PythonImport, EdgeKind::PythonReference),
        &declaration,
    )
    .is_empty());
    lang.files.insert(
        declaration.clone(),
        LangFileFacts {
            path: declaration.clone(),
            ..LangFileFacts::default()
        },
    );
    assert!(references(
        ReferenceFacts::Lang(&lang, EdgeKind::PythonImport, EdgeKind::PythonReference),
        &declaration,
    )
    .is_empty());
    lang.declarations
        .insert("Greeter".to_string(), BTreeSet::from([declaration.clone()]));
    assert!(references(
        ReferenceFacts::Lang(&lang, EdgeKind::PythonImport, EdgeKind::PythonReference),
        &declaration,
    )
    .is_empty());

    let mut swift = SwiftFactMap::default();
    assert!(references(ReferenceFacts::Swift(&swift), &declaration).is_empty());
    swift
        .declarations
        .insert("Greeter".to_string(), BTreeSet::from([declaration.clone()]));
    swift.files.insert(
        declaration.clone(),
        SwiftFileFacts {
            path: declaration.clone(),
            references: vec!["Greeter".to_string()],
            ..SwiftFileFacts::default()
        },
    );
    assert!(references(ReferenceFacts::Swift(&swift), &declaration).is_empty());

    let mut dotnet = DotnetFactMap::default();
    assert!(references(ReferenceFacts::Dotnet(&dotnet), &declaration).is_empty());
    dotnet
        .declarations
        .insert("Greeter".to_string(), BTreeSet::from([declaration.clone()]));
    dotnet.files.insert(
        declaration.clone(),
        DotnetFileFacts {
            path: declaration.clone(),
            references: vec!["Greeter".to_string()],
            ..DotnetFileFacts::default()
        },
    );
    assert!(references(ReferenceFacts::Dotnet(&dotnet), &declaration).is_empty());
}

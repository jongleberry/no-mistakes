use super::*;
use std::path::Path;

#[test]
fn swift_imports_build_filtered_targets_once_for_matching_roots_and_module() {
    let sources = [p("Client/App/A.swift"), p("Client/App/B.swift")];
    let core = p("Client/Core/Core.swift");
    let mut facts = crate::codebase::swift::SwiftFactMap::default();
    facts.packages.push(app_package());
    facts.packages.push(crate::codebase::swift::SwiftPackageFacts {
        package_root: p("Client/Core"),
        ..Default::default()
    });
    for source in &sources {
        let mut file = swift_file(source, Some("App"), Vec::new());
        file.imports.push("Core".into());
        facts.files.insert(source.clone(), file);
    }
    facts.files_by_target.insert(
        "Core".into(),
        BTreeSet::from([core.clone(), p("Other/Core/Core.swift")]),
    );

    let mut edges = Vec::new();
    let mut builds = 0;
    collect_swift_imports_with_observer(
        &facts,
        &mut edges,
        &crate::codebase::analysis_session::PathInterner::new(),
        || builds += 1,
    );
    assert_eq!(edges.len(), sources.len());
    for source in sources {
        assert!(edges.contains(&(NodeId::file(source), NodeId::file(core.clone()), EdgeKind::SwiftImport)));
    }
    assert_eq!(builds, 1);
}

#[test]
fn swift_references_do_not_select_duplicate_symbols_from_unrelated_packages() {
    let source = p("Client/App/Sources/App/App.swift");
    let declared = p("Client/Core/Sources/Core/Client.swift");
    let unrelated = p("Other/Core/Sources/Core/Client.swift");
    let mut facts = crate::codebase::swift::SwiftFactMap::default();
    facts
        .files
        .insert(source.clone(), swift_file(&source, Some("App"), vec!["Client", "Response", "Request"]));
    facts
        .files
        .insert(declared.clone(), swift_file(&declared, Some("Core"), Vec::new()));
    facts
        .files
        .insert(unrelated.clone(), swift_file(&unrelated, Some("Core"), Vec::new()));
    facts.declarations.insert(
        "Client".to_string(),
        BTreeSet::from([declared.clone(), unrelated.clone()]),
    );
    for name in ["Response", "Request"] {
        facts.declarations.insert(name.into(), BTreeSet::from([declared.clone()]));
    }
    facts.packages.extend([
        app_package(),
        crate::codebase::swift::SwiftPackageFacts {
            package_root: p("Client/Core"),
            ..Default::default()
        },
        crate::codebase::swift::SwiftPackageFacts {
            package_root: p("Other/Core"),
            ..Default::default()
        },
    ]);
    let mut edges = Vec::new();
    let mut lookups = 0;
    collect_swift_references_with_owner(
        &facts,
        &mut edges,
        &crate::codebase::analysis_session::PathInterner::new(),
        |path| {
            lookups += 1;
            swift_owning_package(&facts, path)
        },
    );
    assert_eq!(lookups, facts.files.len());
    assert!(edges.contains(&(
        NodeId::file(source),
        NodeId::file(declared),
        EdgeKind::SwiftReference
    )));
    assert!(!edges.iter().any(|(_, target, kind)| {
        *kind == EdgeKind::SwiftReference && target.as_file() == Some(&unrelated)
    }));
}

fn swift_file(
    path: &Path,
    target: Option<&str>,
    references: Vec<&str>,
) -> crate::codebase::swift::SwiftFileFacts {
    crate::codebase::swift::SwiftFileFacts {
        path: path.to_path_buf(),
        target: target.map(str::to_string),
        references: references.into_iter().map(str::to_string).collect(),
        ..Default::default()
    }
}

fn app_package() -> crate::codebase::swift::SwiftPackageFacts {
    crate::codebase::swift::SwiftPackageFacts { package_root: p("Client/App"), local_package_paths: vec!["../Core".to_string()], local_package_bindings: BTreeMap::from([("../Core".to_string(), "core".to_string())]), targets: BTreeMap::from([("App".to_string(), crate::codebase::swift::SwiftTargetFacts { name: "App".to_string(), product_packages: BTreeMap::from([("Core".to_string(), "core".to_string())]), dependencies: vec!["Core".to_string()], ..Default::default() })]), ..Default::default() }
}

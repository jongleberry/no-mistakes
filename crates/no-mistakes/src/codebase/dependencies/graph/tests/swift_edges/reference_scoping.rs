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
    collect_scoped_swift_imports(
        &facts,
        &mut edges,
        &crate::codebase::analysis_session::PathInterner::new(),
        &SwiftScope::new(&facts),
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
    let scope = SwiftScope::with_owner(&facts, |path| {
        lookups += 1;
        swiftpm_owning_package(&facts, path)
    });
    collect_scoped_swift_references(&facts, &mut edges, &PathInterner::new(), &scope);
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

fn ui_package(with_roots: bool) -> crate::codebase::swift::SwiftPackageFacts {
    let root = |rel: &str| {
        if with_roots {
            vec![p(rel)]
        } else {
            Vec::new()
        }
    };
    crate::codebase::swift::SwiftPackageFacts {
        package_root: p("Client/UI"),
        products: BTreeMap::from([
            ("Strings".to_string(), vec!["Strings".to_string()]),
            ("Screens".to_string(), vec!["Screens".to_string()]),
        ]),
        targets: BTreeMap::from([
            ("CoreTypes".to_string(), crate::codebase::swift::SwiftTargetFacts {
                name: "CoreTypes".to_string(),
                roots: root("Client/UI/Sources/CoreTypes"),
                ..Default::default()
            }),
            ("Strings".to_string(), crate::codebase::swift::SwiftTargetFacts {
                name: "Strings".to_string(),
                dependencies: vec!["CoreTypes".to_string()],
                roots: root("Client/UI/Sources/Strings"),
                ..Default::default()
            }),
            ("Screens".to_string(), crate::codebase::swift::SwiftTargetFacts {
                name: "Screens".to_string(),
                dependencies: vec!["Strings".to_string()],
                roots: root("Client/UI/Sources/Screens"),
                ..Default::default()
            }),
            ("UITests".to_string(), crate::codebase::swift::SwiftTargetFacts {
                name: "UITests".to_string(),
                is_test: true,
                dependencies: vec!["Strings".to_string(), "Screens".to_string()],
                roots: root("Client/UI/Tests/UITests"),
                ..Default::default()
            }),
        ]),
        ..Default::default()
    }
}

fn mobile_package(with_roots: bool, import_ui: bool) -> crate::codebase::swift::SwiftPackageFacts {
    let roots = if with_roots {
        vec![p("Client/Mobile/Sources/Mobile")]
    } else {
        Vec::new()
    };
    let import_packages = if import_ui {
        BTreeSet::from(["ui".to_string()])
    } else {
        BTreeSet::new()
    };
    crate::codebase::swift::SwiftPackageFacts {
        package_root: p("Client/Mobile"),
        local_package_paths: vec!["../UI".to_string()],
        local_package_bindings: BTreeMap::from([("../UI".to_string(), "ui".to_string())]),
        targets: BTreeMap::from([(
            "Mobile".to_string(),
            crate::codebase::swift::SwiftTargetFacts {
                name: "Mobile".to_string(),
                dependencies: vec!["Strings".to_string()],
                product_packages: BTreeMap::from([("Strings".to_string(), "ui".to_string())]),
                import_packages,
                roots,
                ..Default::default()
            },
        )]),
        ..Default::default()
    }
}

fn cross_package_facts(
    with_roots: bool,
    import_ui: bool,
    mutate_ui: impl FnOnce(&mut crate::codebase::swift::SwiftPackageFacts),
) -> (crate::codebase::swift::SwiftFactMap, PathBuf, PathBuf, PathBuf, PathBuf, PathBuf) {
    let mobile = p("Client/Mobile/Sources/Mobile/HomeView.swift");
    let strings = p("Client/UI/Sources/Strings/Catalog.swift");
    let core = p("Client/UI/Sources/CoreTypes/SharedId.swift");
    let screens = p("Client/UI/Sources/Screens/ScreenModel.swift");
    let ui_tests = p("Client/UI/Tests/UITests/ScreenModelTests.swift");
    let mut facts = crate::codebase::swift::SwiftFactMap::default();
    facts.files.insert(mobile.clone(), swift_file(&mobile, Some("Mobile"), vec!["title"]));
    facts.files.insert(strings.clone(), swift_file(&strings, Some("Strings"), Vec::new()));
    facts.files.insert(core.clone(), swift_file(&core, Some("CoreTypes"), Vec::new()));
    facts.files.insert(screens.clone(), swift_file(&screens, Some("Screens"), Vec::new()));
    facts.files.insert(ui_tests.clone(), swift_file(&ui_tests, Some("UITests"), Vec::new()));
    facts.declarations.insert(
        "title".to_string(),
        BTreeSet::from([strings.clone(), core.clone(), screens.clone(), ui_tests.clone()]),
    );
    let mut ui = ui_package(with_roots);
    mutate_ui(&mut ui);
    facts.packages.extend([mobile_package(with_roots, import_ui), ui]);
    (facts, mobile, strings, core, screens, ui_tests)
}

#[test]
fn swift_cross_package_references_allow_direct_and_transitive_targets_only() {
    for with_roots in [true, false] {
        let (facts, mobile, strings, core, screens, ui_tests) =
            cross_package_facts(with_roots, false, |_| {});
        let mut edges = Vec::new();
        collect_swift_reference_edges(&facts, &mut edges, &PathInterner::new());
        let has_ref = |target: &Path| {
            edges.contains(&(
                NodeId::file(mobile.clone()),
                NodeId::file(target),
                EdgeKind::SwiftReference,
            ))
        };
        assert!(has_ref(&strings), "direct product target (with_roots={with_roots})");
        assert!(has_ref(&core), "transitive target dep (with_roots={with_roots})");
        assert!(!has_ref(&screens), "unrelated sibling target (with_roots={with_roots})");
        assert!(!has_ref(&ui_tests), "external test target (with_roots={with_roots})");
    }
}

type UiMutator = Box<dyn FnOnce(&mut crate::codebase::swift::SwiftPackageFacts)>;

#[test]
fn swift_cross_package_incomplete_manifests_keep_non_test_targets_visible() {
    let cases: [(&str, bool, UiMutator); 4] = [
        ("partial_products", false, Box::new(|ui| { ui.partial_products.insert("Strings".to_string()); })),
        ("has_unread_products", false, Box::new(|ui| { ui.has_unread_products = true; })),
        ("import_packages", true, Box::new(|_| {})),
        ("manifest_gaps", false, Box::new(|ui| {
            ui.manifest_gaps.push((
                p("Client/UI/Package.swift"),
                crate::codebase::swift::manifest::ManifestGap { line: 1, message: "gap".to_string() },
            ));
        })),
    ];
    for (label, import_ui, mutate_ui) in cases {
        let (facts, mobile, strings, core, screens, ui_tests) =
            cross_package_facts(true, import_ui, mutate_ui);
        let mut edges = Vec::new();
        collect_swift_reference_edges(&facts, &mut edges, &PathInterner::new());
        let has_ref = |target: &Path| {
            edges.contains(&(
                NodeId::file(mobile.clone()),
                NodeId::file(target),
                EdgeKind::SwiftReference,
            ))
        };
        assert!(has_ref(&strings), "{label}: strings");
        assert!(has_ref(&core), "{label}: core");
        assert!(has_ref(&screens), "{label}: screens must stay visible");
        assert!(!has_ref(&ui_tests), "{label}: external test target must stay blocked");
    }
}

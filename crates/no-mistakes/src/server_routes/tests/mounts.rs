#[test]
fn mount_resolver_ignores_unresolvable_and_non_relative_imports() {
    let parent = PathBuf::from("/repo/parent.ts");
    let mut parent_facts = FileFacts::default();
    parent_facts.mounts.push(MountSite {
        parent: "api".to_string(),
        child: "externalRouter".to_string(),
        prefix: Some("/external".to_string()),
    });
    parent_facts.imports.push(ImportBinding {
        local: "externalRouter".to_string(),
        imported: "default".to_string(),
        source: "pkg".to_string(),
    });

    let facts = HashMap::from([(parent, parent_facts)]);
    assert!(super::mounts::test_support::resolve_mounts(&facts).is_empty());
}

#[test]
fn mount_resolver_covers_import_binding_fallbacks_and_cycles() {
    let parent = PathBuf::from("/repo/parent.ts");
    let local = PathBuf::from("/repo/local.ts");
    let ambiguous = PathBuf::from("/repo/ambiguous.ts");

    let mut parent_facts = FileFacts::default();
    parent_facts.bindings.insert(
        "api".to_string(),
        Binding {
            framework: Framework::Express,
            prefixes: vec![],
        },
    );
    for child in [
        "sameName",
        "localExport",
        "localBinding",
        "aliasToExport",
        "aliasToBinding",
    ] {
        parent_facts.mounts.push(MountSite {
            parent: "api".to_string(),
            child: child.to_string(),
            prefix: Some(format!("/{child}")),
        });
        parent_facts.imports.push(ImportBinding {
            local: child.to_string(),
            imported: if child.starts_with("alias") {
                "missing".to_string()
            } else {
                child.to_string()
            },
            source: "./local.ts".to_string(),
        });
    }
    parent_facts.mounts.push(MountSite {
        parent: "api".to_string(),
        child: "ambiguous".to_string(),
        prefix: Some("/ambiguous".to_string()),
    });
    parent_facts.imports.push(ImportBinding {
        local: "ambiguous".to_string(),
        imported: "missing".to_string(),
        source: "./ambiguous.ts".to_string(),
    });

    let mut local_facts = FileFacts::default();
    local_facts.bindings.insert(
        "sameName".to_string(),
        Binding {
            framework: Framework::Express,
            prefixes: vec![],
        },
    );
    local_facts.bindings.insert(
        "localBinding".to_string(),
        Binding {
            framework: Framework::Express,
            prefixes: vec![],
        },
    );
    local_facts.bindings.insert(
        "aliasToBinding".to_string(),
        Binding {
            framework: Framework::Express,
            prefixes: vec![],
        },
    );
    local_facts
        .exports
        .insert("localExport".to_string(), "localBinding".to_string());
    local_facts
        .exports
        .insert("aliasToExport".to_string(), "localBinding".to_string());

    let mut ambiguous_facts = FileFacts::default();
    ambiguous_facts
        .exports
        .insert("one".to_string(), "one".to_string());
    ambiguous_facts
        .exports
        .insert("two".to_string(), "two".to_string());

    let facts = HashMap::from([
        (parent, parent_facts),
        (local.clone(), local_facts),
        (ambiguous, ambiguous_facts),
    ]);
    let mounts = super::mounts::test_support::resolve_mounts(&facts);
    assert!(mounts
        .iter()
        .any(|mount| mount.child_file == local && mount.child == "sameName"));
    assert!(mounts
        .iter()
        .any(|mount| mount.child_file == local && mount.child == "localBinding"));

    let site = RouteSite {
        file: local.clone(),
        line: 1,
        binding: "localBinding".to_string(),
        method: "get".to_string(),
        raw_path: "/leaf".to_string(),
        path: "/leaf".to_string(),
        query_params: Vec::new(),
        framework: Framework::Express,
        implicit_head: false,
    };
    let prefixes = super::mounts::prefixes_for(&site, &facts, &mounts);
    assert!(prefixes
        .iter()
        .any(|prefix| prefix.reported.contains("localExport")));

    let missing_parent = [super::mounts::ResolvedMount {
        parent_file: PathBuf::from("/repo/missing.ts"),
        hono: false,
        parent: "missing".to_string(),
        child_file: local.clone(),
        child: "localBinding".to_string(),
        prefix: Some("/orphan".to_string()),
    }];
    let prefixes = super::mounts::prefixes_for(&site, &facts, &missing_parent);
    assert_eq!(prefixes[0].reported, "/orphan");
    assert_eq!(prefixes.len(), 1);
}

#[test]
fn report_builder_includes_diagnostics_and_dynamic_summary() {
    let root = PathBuf::from("/repo");
    let file = root.join("api.ts");
    let mut facts = FileFacts::default();
    facts.diagnostics.push((3, "unsupported route".to_string()));
    facts.bindings.insert(
        "api".to_string(),
        Binding {
            framework: Framework::Express,
            prefixes: vec![],
        },
    );
    facts.routes.push(RouteSite {
        file: file.clone(),
        line: 4,
        binding: "api".to_string(),
        method: "get".to_string(),
        raw_path: "/users/:id".to_string(),
        path: "/users/:id".to_string(),
        query_params: Vec::new(),
        framework: Framework::Express,
        implicit_head: false,
    });

    let tsconfig = crate::codebase::ts_resolver::TsConfig {
        dir: root.clone(),
        paths_dir: root.clone(),
        paths: Vec::new(),
        base_url: None,
    };
    let resolver = crate::codebase::ts_resolver::ImportResolver::new(&tsconfig);
    let report =
        graph::build_report_with_resolver(&root, &HashMap::from([(file, facts)]), None, &resolver);
    assert_eq!(report.diagnostics[0].file, "api.ts");
    assert_eq!(report.diagnostics[0].line, 3);
    assert_eq!(report.summary.dynamic_routes, 1);
}

#[test]
fn mount_resolver_covers_single_export_none_and_cycle_guards() {
    let parent = PathBuf::from("/repo/parent.ts");
    let child = PathBuf::from("/repo/child.ts");

    let mut parent_facts = FileFacts::default();
    parent_facts.bindings.insert(
        "api".to_string(),
        Binding {
            framework: Framework::Express,
            prefixes: vec!["/root".to_string()],
        },
    );
    for local in ["onlyDefault", "ambiguous"] {
        parent_facts.imports.push(ImportBinding {
            local: local.to_string(),
            imported: "default".to_string(),
            source: "./child.ts".to_string(),
        });
        parent_facts.mounts.push(MountSite {
            parent: "api".to_string(),
            child: local.to_string(),
            prefix: Some(format!("/{local}")),
        });
    }

    let mut child_facts = FileFacts::default();
    child_facts.bindings.insert(
        "actual".to_string(),
        Binding {
            framework: Framework::Express,
            prefixes: vec![],
        },
    );
    child_facts
        .exports
        .insert("only".to_string(), "actual".to_string());

    let facts = HashMap::from([(parent.clone(), parent_facts), (child.clone(), child_facts)]);
    let mounts = super::mounts::test_support::resolve_mounts(&facts);
    assert!(mounts.iter().any(|mount| mount.child == "actual"));

    let cycle = [
        resolved_mount(&parent, "api", &child, "actual", ""),
        resolved_mount(&child, "actual", &parent, "api", ""),
    ];
    let site = leaf_site(child, "actual");
    let prefixes = super::mounts::prefixes_for(&site, &facts, &cycle);
    assert!(prefixes.iter().any(|prefix| prefix.reported == "/"));
    assert!(prefixes.iter().any(|prefix| prefix.reported == "/root"));
}

#[test]
fn mount_resolver_covers_local_imported_fallback_and_recursive_prefixes() {
    let parent = PathBuf::from("/repo/parent.ts");
    let child = PathBuf::from("/repo/child.ts");
    let grand = PathBuf::from("/repo/grand/index.ts");

    let mut parent_facts = FileFacts::default();
    parent_facts.bindings.insert(
        "api".to_string(),
        Binding {
            framework: Framework::Express,
            prefixes: vec!["/root".to_string()],
        },
    );
    parent_facts.imports.push(ImportBinding {
        local: "childRouter".to_string(),
        imported: "named".to_string(),
        source: "./child".to_string(),
    });
    parent_facts.mounts.push(MountSite {
        parent: "api".to_string(),
        child: "childRouter".to_string(),
        prefix: Some("/api".to_string()),
    });

    let mut child_facts = FileFacts::default();
    child_facts.bindings.insert(
        "localRouter".to_string(),
        Binding {
            framework: Framework::Express,
            prefixes: vec!["/v1".to_string()],
        },
    );
    child_facts
        .exports
        .insert("named".to_string(), "localRouter".to_string());
    child_facts.imports.push(ImportBinding {
        local: "grandRouter".to_string(),
        imported: "missing".to_string(),
        source: "./grand".to_string(),
    });
    child_facts.mounts.push(MountSite {
        parent: "localRouter".to_string(),
        child: "grandRouter".to_string(),
        prefix: Some("/nested".to_string()),
    });

    let mut grand_facts = FileFacts::default();
    grand_facts.bindings.insert(
        "onlyRouter".to_string(),
        Binding {
            framework: Framework::Express,
            prefixes: vec![],
        },
    );
    grand_facts
        .exports
        .insert("only".to_string(), "onlyRouter".to_string());
    grand_facts.routes.push(RouteSite {
        file: grand.clone(),
        line: 1,
        binding: "onlyRouter".to_string(),
        method: "get".to_string(),
        raw_path: "/leaf".to_string(),
        path: "/leaf".to_string(),
        query_params: Vec::new(),
        framework: Framework::Express,
        implicit_head: false,
    });

    let facts = HashMap::from([
        (parent, parent_facts),
        (child.clone(), child_facts),
        (grand.clone(), grand_facts),
    ]);
    let mounts = super::mounts::test_support::resolve_mounts(&facts);
    assert!(mounts
        .iter()
        .any(|mount| mount.child_file == child && mount.child == "localRouter"));
    assert!(mounts
        .iter()
        .any(|mount| mount.child_file == grand && mount.child == "onlyRouter"));

    let prefixes = super::mounts::prefixes_for(&facts[&grand].routes[0], &facts, &mounts);
    assert!(prefixes
        .iter()
        .any(|prefix| prefix.reported == "/api/nested"));
    assert!(prefixes
        .iter()
        .any(|prefix| prefix.reported == "/root/api/nested"));
}

#[test]
fn mount_resolver_stops_optional_prefix_cycles_and_keeps_shared_ancestors() {
    let parent = PathBuf::from("/repo/parent.ts");
    let child = PathBuf::from("/repo/child.ts");
    let mut parent_facts = FileFacts::default();
    parent_facts.bindings.insert(
        "api".to_string(),
        Binding {
            framework: Framework::Express,
            prefixes: vec!["/root".to_string()],
        },
    );
    let facts = HashMap::from([
        (parent.clone(), parent_facts),
        (child.clone(), FileFacts::default()),
    ]);
    let optional_cycle = [
        resolved_mount(&parent, "api", &child, "actual", "/:id?"),
        resolved_mount(&child, "actual", &parent, "api", ""),
    ];
    let site = leaf_site(child.clone(), "actual");
    let prefixes = super::mounts::prefixes_for(&site, &facts, &optional_cycle);
    assert_eq!(prefixes.len(), 2);
    assert!(prefixes.iter().any(|prefix| {
        prefix.reported == "/:id" && prefix.matching.as_deref() == Some("/:id?")
    }));
    assert!(prefixes.iter().any(|prefix| {
        prefix.reported == "/root/:id" && prefix.matching.as_deref() == Some("/root/:id?")
    }));

    let super_root = PathBuf::from("/repo/super.ts");
    let root = PathBuf::from("/repo/root.ts");
    let branch_a = PathBuf::from("/repo/branch_a.ts");
    let branch_b = PathBuf::from("/repo/branch_b.ts");
    let shared_mounts = [
        resolved_mount(&super_root, "app", &root, "api", "/api"),
        resolved_mount(&root, "api", &branch_a, "router", "/a"),
        resolved_mount(&root, "api", &branch_b, "router", "/b"),
        resolved_mount(&branch_a, "router", &child, "actual", "/items"),
        resolved_mount(&branch_b, "router", &child, "actual", "/records"),
    ];
    let shared_prefixes = super::mounts::prefixes_for(&site, &HashMap::new(), &shared_mounts);
    assert!(shared_prefixes.iter().any(|p| p.reported == "/api/a/items"));
    assert!(shared_prefixes
        .iter()
        .any(|p| p.reported == "/api/b/records"));
}

#[test]
fn mount_resolver_memoizes_deep_diamond_acyclic_mounts() {
    let mut mounts = Vec::new();
    let layer_file = |layer: usize, side: &str| PathBuf::from(format!("/repo/l{layer}_{side}.ts"));
    let leaf = PathBuf::from("/repo/leaf.ts");
    for side in ["a", "b"] {
        mounts.push(resolved_mount(
            &layer_file(0, side),
            "r",
            &leaf,
            "leaf",
            "/",
        ));
    }
    for layer in 0..24 {
        for parent_side in ["a", "b"] {
            for child_side in ["a", "b"] {
                mounts.push(resolved_mount(
                    &layer_file(layer + 1, parent_side),
                    "r",
                    &layer_file(layer, child_side),
                    "r",
                    "/",
                ));
            }
        }
    }
    let prefixes =
        super::mounts::prefixes_for(&leaf_site(leaf.clone(), "leaf"), &HashMap::new(), &mounts);
    assert_eq!(prefixes.len(), 1);
    assert_eq!(prefixes[0].reported, "/");

    let (cycle_a, cycle_b) = (PathBuf::from("/repo/c1.ts"), PathBuf::from("/repo/c2.ts"));
    for side in ["a", "b"] {
        mounts.push(resolved_mount(
            &cycle_a,
            "c1",
            &layer_file(24, side),
            "r",
            "/",
        ));
    }
    mounts.push(resolved_mount(&cycle_b, "c2", &cycle_a, "c1", "/"));
    mounts.push(resolved_mount(&cycle_a, "c1", &cycle_b, "c2", "/"));
    let raw = super::mounts::mount_prefixes(&leaf, "leaf", &HashMap::new(), &mounts);
    assert!(
        raw.len() < 200,
        "diamond above cycle must stay linear: {}",
        raw.len()
    );
    let cyclic = super::mounts::prefixes_for(&leaf_site(leaf, "leaf"), &HashMap::new(), &mounts);
    assert_eq!(cyclic.len(), 1);
    assert_eq!(cyclic[0].reported, "/");
}

#[test]
fn mount_resolver_preserves_acyclic_paths_through_shared_cyclic_nodes() {
    let file = |name: &str| PathBuf::from(format!("/repo/{name}.ts"));
    let mounts: Vec<_> = [
        ("a", "s", "/a"),
        ("b", "s", "/a"),
        ("c", "a", "/x"),
        ("c", "b", "/x"),
        ("a", "c", "/y"),
        ("e", "a", "/z"),
    ]
    .into_iter()
    .map(|(parent, child, prefix)| {
        resolved_mount(&file(parent), parent, &file(child), child, prefix)
    })
    .collect();
    let prefixes =
        super::mounts::prefixes_for(&leaf_site(file("s"), "s"), &HashMap::new(), &mounts);
    assert!(
        prefixes.iter().any(|prefix| prefix.reported == "/z/y/x/a"),
        "expected /z/y/x/a from S -> B -> C -> A -> E: {prefixes:#?}"
    );
}

fn resolved_mount(
    parent_file: &Path,
    parent: &str,
    child_file: &Path,
    child: &str,
    prefix: &str,
) -> super::mounts::ResolvedMount {
    super::mounts::ResolvedMount {
        parent_file: parent_file.to_path_buf(),
        hono: false,
        parent: parent.to_string(),
        child_file: child_file.to_path_buf(),
        child: child.to_string(),
        prefix: Some(prefix.to_string()),
    }
}

fn leaf_site(file: PathBuf, binding: &str) -> RouteSite {
    RouteSite {
        file,
        line: 1,
        binding: binding.to_string(),
        method: "get".to_string(),
        raw_path: "/leaf".to_string(),
        path: "/leaf".to_string(),
        query_params: Vec::new(),
        framework: Framework::Express,
        implicit_head: false,
    }
}

#[test]
fn hono_willow_expands_shared_router_once() {
    let prepared = prepare_analysis(&fixture("hono-willow"), None).unwrap();
    let facts = prepared
        .source_files
        .iter()
        .filter_map(|path| {
            let file = prepared.facts.get(path)?.server_routes.as_ref()?;
            Some((path.clone(), file.clone()))
        })
        .collect();
    let mounts = super::mounts::test_support::resolve_mounts(&facts);
    assert_eq!(mounts.iter().filter(|m| m.parent == "router").count(), 1);
}

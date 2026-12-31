use super::*;

#[test]
fn call_resolution_follows_immutable_aliases_and_reexported_defaults_only() {
    let (root, graph) = call_fixture_graph();
    let aliases = root.join("src/aliases.mts");
    let roots = graph.expand_call_roots(&[CallRoot::File(aliases.clone())]);
    let traces = graph.call_traces(&roots, CallTraversal::Direct, None);

    assert!(graph.call_traces(&[NodeId::file(&aliases)], CallTraversal::Direct, None).iter().any(
        |trace| matches!(&trace.target, NodeId::Symbol { symbol, .. } if symbol.starts_with("<anonymous:")),
    ));

    assert_eq!(
        traces
            .iter()
            .filter(|trace| has_symbol(
                &trace.target,
                &root.join("src/alias-target.mts"),
                "importedTarget"
            ))
            .count(),
        3,
        "module, anonymous callback, and nested function aliases retain canonical call edges"
    );
    for callee in ["first", "second", "propertyImport"] {
        assert!(
            graph.resolved_call_sites().iter().any(|site| {
                site.file.as_ref() == aliases.as_path()
                    && site.source_callee == std::sync::Arc::from(callee)
                    && matches!(
                        &site.target,
                        ResolvedCallTarget::ModuleExport {
                            repository_target: Some(repo_target),
                            ..
                        } if repo_target.0.as_ref() == root.join("src/alias-target.mts") && repo_target.1.as_ref() == "importedTarget"
                    )
            }),
            "{callee} must retain its imported target before graph edge deduplication"
        );
    }
    assert!(graph.resolved_call_sites().iter().any(|site| {
        site.file.as_ref() == aliases.as_path()
            && site.source_callee == std::sync::Arc::from("moduleAlias")
            && matches!(
                &site.target,
                ResolvedCallTarget::ModuleExport {
                    repository_target: Some(repo_target),
                    ..
                } if repo_target.0.as_ref() == root.join("src/alias-target.mts") && repo_target.1.as_ref() == "importedTarget"
            )
    }));
    for callee in ["cycle", "cycleFromB"] {
        assert!(
            graph.resolved_call_sites().iter().any(|site| {
                site.file.as_ref() == aliases.as_path()
                    && site.source_callee == std::sync::Arc::from(callee)
                    && matches!(
                        &site.target,
                        ResolvedCallTarget::ModuleExport {
                            repository_target: Some(repo_target),
                            ..
                        } if repo_target.0.as_ref() == root.join("src/star-cycle-provider.mts") && repo_target.1.as_ref() == "cycle"
                    )
            }),
            "{callee} must resolve through the cyclic barrel to its concrete provider"
        );
    }
    for (callee, expected_export, expected_scope) in [
        ("targets.importedTarget", "importedTarget", "importedTarget"),
        ("targets.default", "default", "defaultTarget"),
    ] {
        let matching_sites = graph
            .resolved_call_sites()
            .iter()
            .filter(|site| site.file.as_ref() == aliases.as_path() && site.source_callee == std::sync::Arc::from(callee))
            .collect::<Vec<_>>();
        assert!(
            matching_sites.iter().any(|site| {
                matches!(
                    &site.target,
                    ResolvedCallTarget::ModuleExport {
                        specifier,
                        export_path,
                        repository_target: Some(repo_target),
                        ..
                    } if specifier.as_ref() == "./alias-target.mts"
                        && export_path.as_ref() == expected_export
                        && repo_target.0.as_ref() == root.join("src/alias-target.mts").as_path()
                        && repo_target.1.as_ref() == expected_scope
                )
            }),
            "a namespace member must retain its concrete export target: {callee}: {matching_sites:#?}"
        );
    }
    assert!(graph.resolved_call_sites().iter().any(|site| {
        site.file.as_ref() == aliases.as_path()
            && site.source_callee == std::sync::Arc::from("remote")
            && matches!(
                &site.target,
                ResolvedCallTarget::ModuleExport {
                    specifier,
                    export_path,
                    repository_target: None,
                    ..
                } if specifier.as_ref() == "unresolved-runtime-library" && export_path.as_ref() == "remote"
            )
    }));
    assert!(graph.resolved_call_sites().iter().any(|site| {
        site.file.as_ref() == aliases.as_path()
            && site.source_callee == std::sync::Arc::from("importedExternal")
            && matches!(
                &site.target,
                ResolvedCallTarget::ModuleExport {
                    specifier,
                    export_path,
                    repository_target: None,
                    ..
                } if specifier.as_ref() == "vitest" && export_path.as_ref() == "mock"
            )
    }));
    assert!(graph.resolved_call_sites().iter().any(|site| {
        site.file.as_ref() == aliases.as_path()
            && site.source_callee == std::sync::Arc::from("second")
            && matches!(
                &site.target,
                ResolvedCallTarget::ModuleExport {
                    repository_target: Some(repo_target),
                    ..
                } if repo_target.0.as_ref() == root.join("src/alias-target.mts") && repo_target.1.as_ref() == "importedTarget"
            )
    }));
    assert!(traces.iter().any(|trace| has_symbol(
        &trace.target,
        &root.join("src/alias-target.mts"),
        "defaultTarget"
    )));
    assert!(
        !traces.iter().any(|trace| {
            has_symbol(
                &trace.target,
                &root.join("src/mixed-star-callable.mts"),
                "collision",
            )
        }),
        "a non-callable export-star collision must not select the callable branch"
    );
    assert!(
        !traces.iter().any(|trace| {
            has_symbol(
                &trace.target,
                &root.join("src/mixed-star-callable.mts"),
                "externalCollision",
            )
        }),
        "an unresolved export-star candidate must not select the visible callable branch"
    );
    for (callee, expected_scope) in [
        ("exportedAlias", "importedTarget"),
        ("defaultAlias", "defaultTarget"),
    ] {
        assert!(
            graph.resolved_call_sites().iter().any(|site| {
                site.file.as_ref() == aliases.as_path()
                    && site.source_callee == std::sync::Arc::from(callee)
                    && matches!(
                        &site.target,
                        ResolvedCallTarget::ModuleExport {
                            repository_target: Some(repo_target),
                            ..
                        } if repo_target.0.as_ref() == root.join("src/alias-target.mts") && repo_target.1.as_ref() == expected_scope
                    )
            }),
            "{callee} must follow an exported immutable local alias"
        );
    }
    assert!(
        graph.resolved_call_sites().iter().any(|site| {
            site.file.as_ref() == aliases.as_path()
                && site.source_callee == std::sync::Arc::from("localExportAlias")
                && matches!(
                    &site.target,
                    ResolvedCallTarget::ModuleExport {
                        repository_target: Some(repo_target),
                        ..
                    } if repo_target.0.as_ref() == root.join("src/exported-local-aliases.mts") && repo_target.1.as_ref() == "localTarget"
                )
        }),
        "an exported local alias must retain its local callable target"
    );
    assert!(graph.resolved_call_sites().iter().any(|site| {
        site.file.as_ref() == aliases.as_path()
            && site.source_callee == std::sync::Arc::from("window.setTimeout")
            && matches!(site.target, ResolvedCallTarget::Global { .. })
    }));
    assert!(graph.resolved_call_sites().iter().any(|site| {
        site.file.as_ref() == aliases.as_path()
            && site.source_callee == std::sync::Arc::from("externalMock")
            && matches!(
                &site.target,
                ResolvedCallTarget::ModuleExport {
                    specifier,
                    export_path,
                    repository_target: None,
                    ..
                } if specifier.as_ref() == "vitest" && export_path.as_ref() == "mock"
            )
    }));
    let same_line_calls = graph
        .resolved_call_sites()
        .iter()
        .filter(|site| {
            site.file.as_ref() == aliases.as_path()
                && matches!(site.source_callee.as_ref(), "setTimeout" | "clearTimeout")
        })
        .collect::<Vec<_>>();
    assert_eq!(same_line_calls.len(), 2);
    assert!(
        same_line_calls[0].offset < same_line_calls[1].offset,
        "same-line call sites retain ordered source offsets"
    );
    for callee in [
        "defaultThroughStar",
        "ambiguous",
        "mutable",
        "mutableDeclaration",
        "cycleA",
        "collision",
        "externalCollision",
        "window.setTimeout",
        "targets.deep.member",
        "hidden",
        "missingReexport",
        "absentThroughStar",
    ] {
        assert!(
            graph.resolved_call_sites().iter().any(|site| {
                site.file.as_ref() == aliases.as_path()
                    && site.source_callee == std::sync::Arc::from(callee)
                    && matches!(site.target, ResolvedCallTarget::Unknown)
            }),
            "{callee} must remain unknown rather than guessed"
        );
    }
}

#[test]
fn reassigned_exports_do_not_resolve_as_callable_imports() {
    let (root, graph) = call_fixture_graph();
    let consumer = root.join("src/reassigned-export-consumer.mts");

    assert!(graph.resolved_call_sites().iter().any(|site| {
        site.file.as_ref() == consumer.as_path()
            && site.source_callee == std::sync::Arc::from("target")
            && site.target == ResolvedCallTarget::Unknown
    }));
}

#[derive(Clone)]
enum ExportTrack {
    Origin(PlaywrightTestOrigin),
    Namespace(String),
    PwNamespace,
}

fn collect_playwright_test_exports(program: &Program<'_>) -> (Vec<PlaywrightTestExport>, Vec<String>) {
    let mut tracked: HashMap<&str, ExportTrack> = HashMap::new();
    let mut merge_tests: HashSet<&str> = HashSet::new();
    let mut test_exports = Vec::new();
    let mut star_reexports = Vec::new();
    let (req_types, page_types, ns_types) = collect_pw_type_names(&program.body);
    let kind_of = |ty: &oxc_ast::ast::TSType<'_>| pw_type_kind_in_sets(ty, &req_types, &page_types, &ns_types);
    let aliases = collect_fixture_aliases(&program.body, &kind_of);
    let mut tracked_fixtures: HashMap<&str, Vec<(String, PlaywrightFixtureKind)>> = HashMap::new();
    seed_playwright_export_imports(&program.body, &mut tracked, &mut merge_tests);

    for stmt in &program.body {
        match stmt {
            Statement::VariableDeclaration(var_decl) => {
                track_export_var_decl(var_decl, &mut tracked, &mut tracked_fixtures, &merge_tests, &aliases, &kind_of, false, &mut test_exports);
            }
            Statement::ExportFromDeclaration(export)
                if export.export_kind == oxc_ast::ast::ImportOrExportKind::Value =>
            {
                collect_from_test_exports(export, &mut test_exports);
            }
            Statement::ExportDeclaration(export) => {
                if let oxc_ast::ast::Declaration::VariableDeclaration(var_decl) = &export.declaration {
                    track_export_var_decl(var_decl, &mut tracked, &mut tracked_fixtures, &merge_tests, &aliases, &kind_of, true, &mut test_exports);
                }
            }
            Statement::ExportNamedDeclaration(export)
                if export.export_kind == oxc_ast::ast::ImportOrExportKind::Value =>
            {
                collect_local_test_exports(export, &tracked, &tracked_fixtures, &mut test_exports);
            }
            Statement::ExportDefaultDeclaration(export) => {
                let (origin, fixtures) = match &export.declaration {
                    oxc_ast::ast::ExportDefaultDeclarationKind::Identifier(id) => (
                        match tracked.get(id.name.as_str()) {
                            Some(ExportTrack::Origin(origin)) => Some(origin.clone()),
                            _ => None,
                        },
                        tracked_fixtures.get(id.name.as_str()).cloned().unwrap_or_default(),
                    ),
                    _ => {
                        let expr = export.declaration.as_expression();
                        (
                            expr.and_then(|e| export_expr_origin(e, &tracked, &merge_tests)),
                            expr.map_or_else(Vec::new, |e| export_expr_fixtures(e, &tracked_fixtures, &aliases, &kind_of)),
                        )
                    }
                };
                if let Some(origin) = origin {
                    test_exports.push(PlaywrightTestExport { exported: "default".into(), origin, fixtures });
                }
            }
            Statement::ExportAllDeclaration(export)
                if export.export_kind == oxc_ast::ast::ImportOrExportKind::Value
                    && export.exported.is_none() =>
            {
                let source = no_mistakes_ts_facts::ast::js_literal(&export.source);
                if matches!(source.as_ref(), "@playwright/test" | "playwright/test") {
                    test_exports.push(PlaywrightTestExport {
                        exported: "test".into(), origin: PlaywrightTestOrigin::Playwright, fixtures: vec![],
                    });
                } else {
                    star_reexports.push(source.to_string());
                }
            }
            _ => {}
        }
    }
    (test_exports, star_reexports)
}

fn seed_playwright_export_imports<'a>(
    stmts: &'a [Statement<'a>],
    tracked: &mut HashMap<&'a str, ExportTrack>,
    merge_tests: &mut HashSet<&'a str>,
) {
    for stmt in stmts {
        let Statement::ImportDeclaration(import) = stmt else {
            continue;
        };
        if import.import_kind != oxc_ast::ast::ImportOrExportKind::Value {
            continue;
        }
        let source = no_mistakes_ts_facts::ast::js_literal(&import.source);
        let is_pw = matches!(source.as_ref(), "@playwright/test" | "playwright/test");
        for spec in import.specifiers.iter().flatten() {
            match spec {
                ImportDeclarationSpecifier::ImportSpecifier(spec) => {
                    if spec.import_kind != oxc_ast::ast::ImportOrExportKind::Value {
                        continue;
                    }
                    let imported = no_mistakes_ts_facts::ast::module_export_name(&spec.imported);
                    let local = spec.local.name.as_str();
                    if is_pw {
                        if imported.as_ref() == "test" {
                            tracked.insert(local, ExportTrack::Origin(PlaywrightTestOrigin::Playwright));
                        } else if imported.as_ref() == "mergeTests" {
                            merge_tests.insert(local);
                        }
                    } else if !matches!(
                        source.as_ref(),
                        "vitest" | "node:test" | "bun:test" | "jest" | "@jest/globals"
                    ) {
                        tracked.insert(
                            local,
                            ExportTrack::Origin(PlaywrightTestOrigin::Imported {
                                source: source.to_string(),
                                imported: imported.to_string(),
                            }),
                        );
                    }
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(spec) => {
                    let track = if is_pw {
                        ExportTrack::PwNamespace
                    } else {
                        ExportTrack::Origin(PlaywrightTestOrigin::Imported {
                            source: source.to_string(),
                            imported: "default".to_string(),
                        })
                    };
                    tracked.insert(spec.local.name.as_str(), track);
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(spec) => {
                    let track = if is_pw {
                        ExportTrack::PwNamespace
                    } else {
                        ExportTrack::Namespace(source.to_string())
                    };
                    tracked.insert(spec.local.name.as_str(), track);
                }
            }
        }
    }
}

fn collect_from_test_exports<'a>(
    export: &'a oxc_ast::ast::ExportFromDeclaration<'a>,
    out: &mut Vec<PlaywrightTestExport>,
) {
    let source = no_mistakes_ts_facts::ast::js_literal(&export.source);
    let is_pw = matches!(source.as_ref(), "@playwright/test" | "playwright/test");
    for spec in &export.specifiers {
        if spec.export_kind != oxc_ast::ast::ImportOrExportKind::Value {
            continue;
        }
        let local = no_mistakes_ts_facts::ast::module_export_name(&spec.local);
        let exported = no_mistakes_ts_facts::ast::module_export_name(&spec.exported);
        if is_pw && local.as_ref() == "test" {
            out.push(PlaywrightTestExport {
                exported: exported.to_string(), origin: PlaywrightTestOrigin::Playwright, fixtures: Vec::new(),
            });
        } else if !is_pw
            && (source.starts_with('.')
                || matches!(local.as_ref(), "test" | "default")
                || exported.as_ref() == "test")
        {
            out.push(PlaywrightTestExport {
                exported: exported.to_string(),
                origin: PlaywrightTestOrigin::Imported {
                    source: source.to_string(),
                    imported: local.to_string(),
                },
                fixtures: Vec::new(),
            });
        }
    }
}

fn collect_local_test_exports<'a>(
    export: &'a oxc_ast::ast::ExportNamedDeclaration<'a>,
    tracked: &HashMap<&'a str, ExportTrack>,
    tracked_fixtures: &HashMap<&'a str, Vec<(String, PlaywrightFixtureKind)>>,
    out: &mut Vec<PlaywrightTestExport>,
) {
    for spec in &export.specifiers {
        if spec.export_kind != oxc_ast::ast::ImportOrExportKind::Value {
            continue;
        }
        let local = no_mistakes_ts_facts::ast::module_export_name(&spec.local);
        let exported = no_mistakes_ts_facts::ast::module_export_name(&spec.exported);
        if let Some(ExportTrack::Origin(origin)) = tracked.get(local.as_ref()) {
            out.push(PlaywrightTestExport {
                exported: exported.to_string(),
                origin: origin.clone(),
                fixtures: tracked_fixtures.get(local.as_ref()).cloned().unwrap_or_default(),
            });
        }
    }
}

include!("playwright_exports_track.rs");

fn collect_type_fixtures<'a>(
    ty: &oxc_ast::ast::TSType<'_>,
    aliases: &HashMap<&'a str, Vec<(String, PlaywrightFixtureKind)>>,
    kind_of: &impl Fn(&oxc_ast::ast::TSType<'_>) -> Option<PlaywrightFixtureKind>,
    out: &mut Vec<(String, PlaywrightFixtureKind)>,
) {
    use oxc_ast::ast::{TSSignature, TSType, TSTypeName};
    match ty {
        TSType::TSTypeLiteral(lit) => {
            for member in &lit.members {
                let TSSignature::TSPropertySignature(sig) = member else {
                    continue;
                };
                let Some(name) = no_mistakes_ts_facts::ast::property_key_name(&sig.key) else {
                    continue;
                };
                let Some(kind) = sig
                    .type_annotation
                    .as_ref()
                    .and_then(|ann| kind_of(&ann.type_annotation))
                else {
                    continue;
                };
                out.push((name.to_string(), kind));
            }
        }
        TSType::TSTypeReference(tr) => {
            if let TSTypeName::IdentifierReference(id) = &tr.type_name {
                if let Some(entries) = aliases.get(id.name.as_str()) {
                    out.extend(entries.iter().cloned());
                }
            }
        }
        TSType::TSIntersectionType(inter) => {
            for part in &inter.types {
                collect_type_fixtures(part, aliases, kind_of, out);
            }
        }
        _ => {}
    }
}

fn collect_fixture_aliases<'a>(
    stmts: &[Statement<'a>],
    kind_of: &impl Fn(&oxc_ast::ast::TSType<'_>) -> Option<PlaywrightFixtureKind>,
) -> HashMap<&'a str, Vec<(String, PlaywrightFixtureKind)>> {
    use oxc_ast::ast::Declaration;
    let mut aliases: HashMap<&'a str, Vec<(String, PlaywrightFixtureKind)>> = HashMap::new();
    for stmt in stmts {
        let decl = match stmt {
            Statement::TSTypeAliasDeclaration(d) => {
                Some((d.id.name.as_str(), Some(&d.type_annotation), None))
            }
            Statement::TSInterfaceDeclaration(d) => {
                Some((d.id.name.as_str(), None, Some(&d.body.body)))
            }
            Statement::ExportDeclaration(e) => match &e.declaration {
                Declaration::TSTypeAliasDeclaration(d) => {
                    Some((d.id.name.as_str(), Some(&d.type_annotation), None))
                }
                Declaration::TSInterfaceDeclaration(d) => {
                    Some((d.id.name.as_str(), None, Some(&d.body.body)))
                }
                _ => None,
            },
            _ => None,
        };
        let Some((name, type_ann, iface_body)) = decl else {
            continue;
        };
        let mut entries = Vec::new();
        if let Some(ty) = type_ann {
            collect_type_fixtures(ty, &aliases, kind_of, &mut entries);
        }
        if let Some(members) = iface_body {
            for member in members {
                let oxc_ast::ast::TSSignature::TSPropertySignature(sig) = member else {
                    continue;
                };
                let Some(prop) = no_mistakes_ts_facts::ast::property_key_name(&sig.key) else {
                    continue;
                };
                let Some(kind) = sig
                    .type_annotation
                    .as_ref()
                    .and_then(|ann| kind_of(&ann.type_annotation))
                else {
                    continue;
                };
                entries.push((prop.to_string(), kind));
            }
        }
        if !entries.is_empty() {
            aliases.insert(name, entries);
        }
    }
    aliases
}

fn extract_extend_fixtures_with<'a>(
    call: &CallExpression<'_>,
    aliases: &HashMap<&'a str, Vec<(String, PlaywrightFixtureKind)>>,
    kind_of: &impl Fn(&oxc_ast::ast::TSType<'_>) -> Option<PlaywrightFixtureKind>,
) -> Vec<(String, PlaywrightFixtureKind)> {
    let mut out = Vec::new();
    if let Some(type_args) = &call.type_arguments {
        for ty in &type_args.params {
            collect_type_fixtures(ty, aliases, kind_of, &mut out);
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out.dedup_by(|a, b| a.0 == b.0);
    out
}

fn collect_pw_type_names<'a>(
    stmts: &'a [Statement<'a>],
) -> (HashSet<&'a str>, HashSet<&'a str>, HashSet<&'a str>) {
    let mut req = HashSet::new();
    let mut page = HashSet::new();
    let mut ns = HashSet::new();
    for stmt in stmts {
        let Statement::ImportDeclaration(import) = stmt else {
            continue;
        };
        let source = no_mistakes_ts_facts::ast::js_literal(&import.source);
        if !matches!(source.as_ref(), "@playwright/test" | "playwright/test") {
            continue;
        }
        for spec in import.specifiers.iter().flatten() {
            match spec {
                ImportDeclarationSpecifier::ImportSpecifier(spec) => {
                    let local = spec.local.name.as_str();
                    match no_mistakes_ts_facts::ast::module_export_name(&spec.imported).as_ref() {
                        "APIRequestContext" => {
                            req.insert(local);
                        }
                        "Page" | "BrowserContext" => {
                            page.insert(local);
                        }
                        "Playwright" => {
                            ns.insert(local);
                        }
                        _ => {}
                    }
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(spec) => {
                    ns.insert(spec.local.name.as_str());
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(spec) => {
                    ns.insert(spec.local.name.as_str());
                }
            }
        }
    }
    (req, page, ns)
}

fn pw_type_kind_in_sets(
    ty: &oxc_ast::ast::TSType<'_>,
    req: &HashSet<&str>,
    page: &HashSet<&str>,
    ns_set: &HashSet<&str>,
) -> Option<PlaywrightFixtureKind> {
    use oxc_ast::ast::{TSType, TSTypeName};
    let TSType::TSTypeReference(tr) = ty else {
        return None;
    };
    let (ns, name) = match &tr.type_name {
        TSTypeName::IdentifierReference(id) => (None, id.name.as_str()),
        TSTypeName::QualifiedName(qn) => match &qn.left {
            TSTypeName::IdentifierReference(ns) => (Some(ns.name.as_str()), qn.right.name.as_str()),
            _ => return None,
        },
        _ => return None,
    };
    match ns {
        None if req.contains(name) => Some(PlaywrightFixtureKind::Request),
        None if page.contains(name) => Some(PlaywrightFixtureKind::Page),
        None if ns_set.contains(name) => Some(PlaywrightFixtureKind::Namespace),
        Some(ns) if ns_set.contains(ns) => match name {
            "APIRequestContext" => Some(PlaywrightFixtureKind::Request),
            "Page" | "BrowserContext" => Some(PlaywrightFixtureKind::Page),
            "Playwright" => Some(PlaywrightFixtureKind::Namespace),
            _ => None,
        },
        _ => None,
    }
}

include!("playwright_custom_fixtures_local.rs");

fn collect_type_fixtures(
    ty: &oxc_ast::ast::TSType<'_>,
    aliases: &HashMap<&str, FixtureList>,
    kind_of: &impl Fn(&oxc_ast::ast::TSType<'_>) -> Option<PlaywrightFixtureKind>,
    out: &mut FixtureList,
) {
    use oxc_ast::ast::{TSType, TSTypeName};
    match ty {
        TSType::TSTypeLiteral(lit) => push_type_literal_fixtures(&lit.members, kind_of, out),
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
        TSType::TSParenthesizedType(paren) => {
            collect_type_fixtures(&paren.type_annotation, aliases, kind_of, out);
        }
        _ => {}
    }
}

include!("playwright_custom_fixtures_aliases.rs");

fn extract_extend_fixtures_with(
    call: &CallExpression<'_>,
    aliases: &HashMap<&str, FixtureList>,
    kind_of: &impl Fn(&oxc_ast::ast::TSType<'_>) -> Option<PlaywrightFixtureKind>,
) -> FixtureList {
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

fn collect_playwright_type_bindings<'a>(stmts: &'a [Statement<'a>]) -> RouterBindings<'a> {
    let mut bindings = RouterBindings::default();
    for stmt in stmts {
        let Statement::ImportDeclaration(import) = stmt else {
            continue;
        };
        let source = no_mistakes_ts_facts::ast::js_literal(&import.source);
        if matches!(source.as_ref(), "@playwright/test" | "playwright/test") {
            collect_playwright_import_bindings(import, &mut bindings);
        }
    }
    bindings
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

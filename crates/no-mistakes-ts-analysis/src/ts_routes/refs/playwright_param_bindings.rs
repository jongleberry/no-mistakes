#[derive(Clone, Copy)]
enum PlaywrightKind {
    Request,
    Page,
    Namespace,
}

fn playwright_ts_type_kind(
    ty: &oxc_ast::ast::TSType<'_>,
    bindings: &RouterBindings<'_>,
) -> Option<PlaywrightKind> {
    use oxc_ast::ast::{TSType, TSTypeName};
    match ty {
        TSType::TSTypeReference(tr) => {
            let (ns, name) = match &tr.type_name {
                TSTypeName::IdentifierReference(id) => (None, id.name.as_str()),
                TSTypeName::QualifiedName(qn) => match &qn.left {
                    TSTypeName::IdentifierReference(ns) => {
                        (Some(ns.name.as_str()), qn.right.name.as_str())
                    }
                    _ => return None,
                },
                _ => return None,
            };
            match ns {
                None if bindings.playwright_request_types.contains(name) => {
                    Some(PlaywrightKind::Request)
                }
                None if bindings.playwright_page_types.contains(name) => Some(PlaywrightKind::Page),
                None if bindings.playwright_ns_types.contains(name) => {
                    Some(PlaywrightKind::Namespace)
                }
                Some(ns) if bindings.playwright_ns_types.contains(ns) => match name {
                    "APIRequestContext" => Some(PlaywrightKind::Request),
                    "Page" | "BrowserContext" => Some(PlaywrightKind::Page),
                    "Playwright" => Some(PlaywrightKind::Namespace),
                    _ => None,
                },
                _ => None,
            }
        }
        _ => None,
    }
}

fn insert_playwright_kind<'a>(
    kind: PlaywrightKind,
    local: &'a str,
    bindings: &mut RouterBindings<'a>,
) {
    match kind {
        PlaywrightKind::Request => insert_shared(&mut bindings.playwright_request, local),
        PlaywrightKind::Page => insert_shared(&mut bindings.playwright_pages, local),
        PlaywrightKind::Namespace => insert_shared(&mut bindings.playwright_namespaces, local),
    }
}

fn bind_playwright_parameters<'a>(
    params: &oxc_ast::ast::FormalParameters<'a>,
    is_pw_callback: bool,
    bindings: &mut RouterBindings<'a>,
) {
    use oxc_ast::ast::{TSSignature, TSType};
    for param in &params.items {
        let Some(ann) = param.type_annotation.as_ref() else {
            continue;
        };
        match (&param.pattern, &ann.type_annotation) {
            (BindingPattern::BindingIdentifier(id), ty) => {
                if let Some(kind) = playwright_ts_type_kind(ty, bindings) {
                    insert_playwright_kind(kind, id.name.as_str(), bindings);
                }
            }
            (BindingPattern::ObjectPattern(obj), TSType::TSTypeLiteral(lit)) => {
                for prop in &obj.properties {
                    let Some(key) = no_mistakes_ts_facts::ast::property_key_name(&prop.key) else {
                        continue;
                    };
                    let Some(local) = router_method_binding_name(&prop.value) else {
                        continue;
                    };
                    let sig_ty = lit.members.iter().find_map(|member| {
                        let TSSignature::TSPropertySignature(sig) = member else {
                            return None;
                        };
                        (no_mistakes_ts_facts::ast::property_key_name(&sig.key).as_deref()
                            == Some(key.as_ref()))
                        .then_some(&sig.type_annotation.as_ref()?.type_annotation)
                    });
                    if let Some(kind) = sig_ty.and_then(|ty| playwright_ts_type_kind(ty, bindings))
                    {
                        insert_playwright_kind(kind, local, bindings);
                    }
                }
            }
            _ => {}
        }
    }
    if is_pw_callback {
        if let Some(BindingPattern::ObjectPattern(obj)) = params.items.first().map(|p| &p.pattern) {
            for prop in &obj.properties {
                let Some(key) = no_mistakes_ts_facts::ast::property_key_name(&prop.key) else {
                    continue;
                };
                let Some(local) = router_method_binding_name(&prop.value) else {
                    continue;
                };
                let kind = match key.as_ref() {
                    "request" => PlaywrightKind::Request,
                    "page" | "context" => PlaywrightKind::Page,
                    "playwright" => PlaywrightKind::Namespace,
                    _ => continue,
                };
                insert_playwright_kind(kind, local, bindings);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BunCallee {
    Spawn,
    Shell,
}

fn bun_semantic<'a>(program: &'a Program<'a>, source: &str) -> Option<oxc_semantic::Semantic<'a>> {
    if !source.contains("Bun") && !source.contains("bun") {
        return None;
    }
    Some(
        oxc_semantic::SemanticBuilder::new()
            .with_build_nodes(true)
            .build(program)
            .semantic,
    )
}

fn resolve_bun_callee(
    semantic: Option<&oxc_semantic::Semantic<'_>>,
    expr: &Expression<'_>,
    depth: usize,
) -> Option<BunCallee> {
    if depth >= 4 {
        return None;
    }
    let semantic = semantic?;
    match unwrap_ts_wrappers(expr) {
        Expression::StaticMemberExpression(member) => {
            is_bun_receiver(semantic, &member.object, depth + 1)
                .then(|| bun_member_kind(member.property.name.as_str()))
                .flatten()
        }
        Expression::Identifier(ident) => {
            let symbol = ident
                .reference_id
                .get()
                .and_then(|r| semantic.scoping().get_reference(r).symbol_id())?;
            let nodes = semantic.nodes();
            let decl = semantic.scoping().symbol_declaration(symbol);
            match nodes.kind(decl) {
                oxc_ast::AstKind::ImportSpecifier(spec) if is_bun_import_decl(nodes, decl) => {
                    (!spec.import_kind.is_type())
                        .then(|| bun_member_kind(spec.imported.name().as_str()))
                        .flatten()
                }
                oxc_ast::AstKind::VariableDeclarator(var) => {
                    let init = var.init.as_ref()?;
                    match &var.id {
                        oxc_ast::ast::BindingPattern::BindingIdentifier(_) => {
                            resolve_bun_callee(Some(semantic), init, depth + 1)
                        }
                        oxc_ast::ast::BindingPattern::ObjectPattern(pat)
                            if is_bun_receiver(semantic, init, depth + 1) =>
                        {
                            pat.properties.iter().find_map(|prop| {
                                let key = (!prop.key.is_computed())
                                    .then(|| no_mistakes_ts_facts::ast::property_key_name(&prop.key))
                                    .flatten()?;
                                let hit = matches!(
                                    &prop.value,
                                    oxc_ast::ast::BindingPattern::BindingIdentifier(b) if b.name == ident.name
                                );
                                hit.then(|| bun_member_kind(key.as_ref())).flatten()
                            })
                        }
                        _ => None,
                    }
                }
                _ => None,
            }
        }
        _ => None,
    }
}

fn bun_member_kind(name: &str) -> Option<BunCallee> {
    match name {
        "spawn" | "spawnSync" => Some(BunCallee::Spawn),
        "$" => Some(BunCallee::Shell),
        _ => None,
    }
}

fn is_bun_import_decl(nodes: &oxc_semantic::AstNodes<'_>, decl: oxc_syntax::node::NodeId) -> bool {
    matches!(
        nodes.parent_kind(decl),
        oxc_ast::AstKind::ImportDeclaration(import)
            if !import.import_kind.is_type()
                && no_mistakes_ts_facts::ast::js_literal(&import.source) == "bun"
    )
}

fn is_bun_receiver(semantic: &oxc_semantic::Semantic<'_>, expr: &Expression<'_>, depth: usize) -> bool {
    if depth >= 4 {
        return false;
    }
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(ident) => {
            let symbol = ident
                .reference_id
                .get()
                .and_then(|r| semantic.scoping().get_reference(r).symbol_id());
            let Some(symbol) = symbol else {
                return ident.name == "Bun";
            };
            let nodes = semantic.nodes();
            let decl = semantic.scoping().symbol_declaration(symbol);
            match nodes.kind(decl) {
                oxc_ast::AstKind::ImportDefaultSpecifier(_)
                | oxc_ast::AstKind::ImportNamespaceSpecifier(_) => is_bun_import_decl(nodes, decl),
                oxc_ast::AstKind::ImportSpecifier(spec) => {
                    is_bun_import_decl(nodes, decl)
                        && !spec.import_kind.is_type()
                        && spec.imported.name().as_str() == "default"
                }
                oxc_ast::AstKind::VariableDeclarator(var) => {
                    matches!(var.id, oxc_ast::ast::BindingPattern::BindingIdentifier(_))
                        && var.init.as_ref().is_some_and(|i| is_bun_receiver(semantic, i, depth + 1))
                }
                _ => false,
            }
        }
        Expression::StaticMemberExpression(member) => {
            member.property.name == "Bun" && is_unshadowed_global_object(semantic, &member.object)
        }
        _ => false,
    }
}

fn is_unshadowed_global_object(semantic: &oxc_semantic::Semantic<'_>, expr: &Expression<'_>) -> bool {
    let Expression::Identifier(ident) = unwrap_ts_wrappers(expr) else {
        return false;
    };
    matches!(ident.name.as_str(), "globalThis" | "global" | "self" | "window")
        && ident
            .reference_id
            .get()
            .is_some_and(|r| semantic.scoping().get_reference(r).symbol_id().is_none())
}

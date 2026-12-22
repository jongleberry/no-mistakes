fn lower_chain(
    chain: &ChainElement<'_>,
    opt: bool,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
    types: &TypeIndex<'_>,
) -> ClientIr {
    match chain {
        ChainElement::TSNonNullExpression(n) => {
            ClientIr::NonNull(Box::new(lower_expr(&n.expression, imports, bindings, types)))
        }
        ChainElement::CallExpression(call) => {
            lower_call(call, opt || call.optional, imports, bindings, types)
        }
        ChainElement::StaticMemberExpression(m) => ClientIr::Member {
            obj: Box::new(lower_expr(&m.object, imports, bindings, types)),
            key: Some(m.property.name.as_str().to_owned()),
            optional: opt || m.optional,
        },
        ChainElement::ComputedMemberExpression(m) => ClientIr::Member {
            obj: Box::new(lower_expr(&m.object, imports, bindings, types)),
            key: static_member_key(&m.expression),
            optional: opt || m.optional,
        },
        ChainElement::PrivateFieldExpression(_) => ClientIr::Other,
    }
}

fn lower_call(
    call: &oxc_ast::ast::CallExpression<'_>,
    optional: bool,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
    types: &TypeIndex<'_>,
) -> ClientIr {
    let callee = unwrap_keep_non_null(&call.callee);
    if let Expression::StaticMemberExpression(m) = callee {
        if m.property.name == "from" && is_sdk_client_class(&m.object, imports, bindings) {
            return if optional || m.optional {
                ClientIr::MaybeSdkClient
            } else {
                ClientIr::SdkClient
            };
        }
        if m.property.name == "resolve"
            && matches!(unwrap_keep_non_null(&m.object), Expression::Identifier(o)
                if o.name == "Promise" && is_global_id(o, bindings))
        {
            if let Some(arg) = call.arguments.first().and_then(|a| a.as_expression()) {
                return ClientIr::Await(Box::new(lower_expr(arg, imports, bindings, types)));
            }
        }
        if m.property.name == "get" {
            if let Expression::Identifier(pool) = unwrap_keep_non_null(&m.object) {
                if let Some(&map) = bindings.get(&pool.span.start) {
                    return ClientIr::MapGet { map };
                }
            }
        }
    }
    if let Expression::Identifier(id) = callee {
        if let Some(&callee) = bindings.get(&id.span.start) {
            let args = call
                .arguments
                .iter()
                .map(|a| match a {
                    Argument::SpreadElement(sp) => {
                        ClientIr::Spread(Box::new(lower_expr(&sp.argument, imports, bindings, types)))
                    }
                    other => other.as_expression().map_or(ClientIr::Other, |e| {
                        lower_expr(e, imports, bindings, types)
                    }),
                })
                .collect();
            return ClientIr::CallIdent {
                callee,
                optional,
                args,
            };
        }
    }
    ClientIr::Other
}

fn lower_inline_obj(
    obj: &ObjectExpression<'_>,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
    types: &TypeIndex<'_>,
) -> ClientIr {
    let entries = obj
        .properties
        .iter()
        .map(|prop| match prop {
            ObjectPropertyKind::ObjectProperty(p) => InlineObjEntry::Prop {
                key: prop_key_name(&p.key),
                value: lower_expr(&p.value, imports, bindings, types),
            },
            ObjectPropertyKind::SpreadProperty(sp) => {
                InlineObjEntry::Spread(lower_expr(&sp.argument, imports, bindings, types))
            }
            ObjectPropertyKind::MethodProperty(m) if m.kind == ObjectMethodKind::Get => {
                InlineObjEntry::Getter {
                    key: prop_key_name(&m.key),
                    returns: m.value.body.as_deref().map_or_else(Vec::new, |b| {
                        collect_fn_return_exprs(b, imports, bindings, types)
                    }),
                }
            }
            ObjectPropertyKind::MethodProperty(m) => InlineObjEntry::Method(prop_key_name(&m.key)),
        })
        .collect();
    ClientIr::InlineObj(entries)
}

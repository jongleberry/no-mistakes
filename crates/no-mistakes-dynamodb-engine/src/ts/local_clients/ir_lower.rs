fn lower_chain(
    chain: &ChainElement<'_>,
    opt: bool,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
    types: &TypeIndex<'_>,
    class_ctx: ClassCtx,
) -> ClientIr {
    match chain {
        ChainElement::TSNonNullExpression(n) => ClientIr::NonNull(Box::new(lower_expr_in_class(
            &n.expression, imports, bindings, types, class_ctx,
        ))),
        ChainElement::CallExpression(call) => {
            lower_call(call, opt || call.optional, imports, bindings, types, class_ctx)
        }
        ChainElement::StaticMemberExpression(m) => {
            let name = m.property.name.as_str().to_owned();
            ClientIr::Member {
                obj: Box::new(lower_expr_in_class(
                    &m.object, imports, bindings, types, class_ctx,
                )),
                key_repr: Some(format!("lit:{name}")),
                key: Some(name),
                optional: opt || m.optional,
            }
        }
        ChainElement::ComputedMemberExpression(m) => ClientIr::Member {
            obj: Box::new(lower_expr_in_class(
                &m.object, imports, bindings, types, class_ctx,
            )),
            key: static_member_key(&m.expression),
            key_repr: expr_key_repr(&m.expression, bindings),
            optional: opt || m.optional,
        },
        ChainElement::PrivateFieldExpression(p) => ClientIr::PrivateField {
            obj: Box::new(lower_expr_in_class(
                &p.object, imports, bindings, types, class_ctx,
            )),
            name: format!("#{}", p.field.name.as_str()),
            optional: opt || p.optional,
        },
    }
}

fn lower_call(
    call: &oxc_ast::ast::CallExpression<'_>,
    optional: bool,
    imports: &TsDynamoImports,
    bindings: &FxHashMap<u32, u32>,
    types: &TypeIndex<'_>,
    class_ctx: ClassCtx,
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
                return ClientIr::PromiseResolve(Box::new(lower_expr_in_class(
                    arg, imports, bindings, types, class_ctx,
                )));
            }
        }
        if m.property.name == "get" {
            if let Expression::Identifier(pool) = unwrap_keep_non_null(&m.object) {
                if let Some(&map) = bindings.get(&pool.span.start) {
                    let key_repr = call
                        .arguments
                        .first()
                        .and_then(|a| a.as_expression())
                        .and_then(|e| expr_key_repr(e, bindings));
                    return ClientIr::MapGet { map, key_repr };
                }
            }
        }
        let obj = lower_expr_in_class(&m.object, imports, bindings, types, class_ctx);
        if matches!(obj, ClientIr::ThisClass { .. } | ClientIr::Ident(_)) {
            return ClientIr::MethodCall {
                obj: Box::new(obj),
                name: m.property.name.as_str().to_owned(),
                optional: optional || m.optional,
            };
        }
    }
    if let Expression::Identifier(id) = callee {
        if let Some(&callee) = bindings.get(&id.span.start) {
            let args = call
                .arguments
                .iter()
                .map(|a| match a {
                    Argument::SpreadElement(sp) => ClientIr::Spread(Box::new(
                        lower_expr_in_class(&sp.argument, imports, bindings, types, class_ctx),
                    )),
                    other => other.as_expression().map_or(ClientIr::Other, |e| {
                        lower_expr_in_class(e, imports, bindings, types, class_ctx)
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
    class_ctx: ClassCtx,
) -> ClientIr {
    let entries = obj
        .properties
        .iter()
        .map(|prop| match prop {
            ObjectPropertyKind::ObjectProperty(p) => InlineObjEntry::Prop {
                key: prop_key_name(&p.key),
                value: lower_expr_in_class(&p.value, imports, bindings, types, class_ctx),
            },
            ObjectPropertyKind::SpreadProperty(sp) => InlineObjEntry::Spread(lower_expr_in_class(
                &sp.argument, imports, bindings, types, class_ctx,
            )),
            ObjectPropertyKind::MethodProperty(m) if m.kind == ObjectMethodKind::Get => {
                InlineObjEntry::Getter {
                    key: prop_key_name(&m.key),
                    returns: m.value.body.as_deref().map_or_else(Vec::new, |b| {
                        collect_fn_return_exprs(b, imports, bindings, types, None)
                    }),
                }
            }
            ObjectPropertyKind::MethodProperty(m) => InlineObjEntry::Method(prop_key_name(&m.key)),
        })
        .collect();
    ClientIr::InlineObj(entries)
}

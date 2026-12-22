#[derive(Clone)]
pub(super) struct ClassFieldWrite {
    pub(super) value: Option<ClientIr>,
    pub(super) reaching: Option<(u32, ClientIr)>,
    pub(super) unsafe_op: bool,
}

pub(super) struct ClassFieldDecl {
    pub(super) is_private_ident: bool,
    pub(super) init: ClientIr,
    pub(super) type_hint: TypeHint,
    pub(super) writes: Vec<ClassFieldWrite>,
}

pub(super) struct ClassDecl {
    pub(super) class_bid: Option<u32>,
    pub(super) fields: FxHashMap<(bool, String), ClassFieldDecl>,
    pub(super) methods: FxHashMap<(bool, String), FactoryDecl>,
    pub(super) ts_private_invalidated: bool,
}

impl Collector<'_> {
    pub(super) fn with_class_static(&mut self, is_static: bool, f: impl FnOnce(&mut Self)) {
        let prev = self.class_ctx_stack.last().copied();
        if let Some((span, _)) = prev { self.class_ctx_stack.push((span, is_static)); }
        f(self);
        if prev.is_some() { self.class_ctx_stack.pop(); }
    }

    pub(super) fn current_class_ctx(&self) -> super::ir::ClassCtx {
        self.class_ctx_stack.last().copied()
    }

    pub(super) fn collect_class_decl(&mut self, class: &Class<'_>) {
        let class_span = class.span.start;
        let class_bid = class.id.as_ref().map(|id| self.record_decl(id.span.start));
        if let Some(bid) = class_bid {
            self.class_by_binding.insert(bid, class_span);
        }
        let mut decl = ClassDecl {
            class_bid,
            fields: FxHashMap::default(),
            methods: FxHashMap::default(),
            ts_private_invalidated: false,
        };
        for elem in &class.body.body {
            match elem {
                oxc_ast::ast::ClassElement::PropertyDefinition(prop) => {
                    let is_private_ident =
                        matches!(prop.key, oxc_ast::ast::PropertyKey::PrivateIdentifier(_));
                    let is_ts_private =
                        prop.accessibility == Some(oxc_ast::ast::TSAccessibility::Private);
                    if !is_private_ident && !is_ts_private {
                        continue;
                    }
                    let name = match &prop.key {
                        oxc_ast::ast::PropertyKey::PrivateIdentifier(p) => format!("#{}", p.name.as_str()),
                        other => { let Some(n) = prop_key_name(other) else { continue }; n }
                    };
                    let ctx = Some((class_span, prop.r#static));
                    let init = prop.value.as_ref().map_or(ClientIr::Absence, |e| {
                        super::ir::lower_expr_in_class(e, self.imports, self.bindings, &self.types, ctx)
                    });
                    let type_hint = prop.type_annotation.as_ref().map_or_else(TypeHint::default, |a| {
                        self.types.is_client_hint(&a.type_annotation)
                    });
                    decl.fields.insert(
                        (prop.r#static, name),
                        ClassFieldDecl { is_private_ident, init, type_hint, writes: Vec::new() },
                    );
                }
                oxc_ast::ast::ClassElement::MethodDefinition(method) => {
                    if method.kind != oxc_ast::ast::MethodDefinitionKind::Method { continue; }
                    let Some(body) = method.value.body.as_deref() else { continue };
                    let name = match &method.key {
                        oxc_ast::ast::PropertyKey::PrivateIdentifier(p) => format!("#{}", p.name.as_str()),
                        other => { let Some(n) = prop_key_name(other) else { continue }; n }
                    };
                    let ctx = Some((class_span, method.r#static));
                    let flow_body = super::flow_ir::lower_flow_body(body, self.imports, self.bindings, &self.types, ctx);
                    let return_exprs = collect_fn_return_exprs(body, self.imports, self.bindings, &self.types, ctx);
                    let (params, rest_param, return_type_hint) =
                        self.extract_factory_sig(None, &method.value.params, method.value.return_type.as_deref());
                    decl.methods.insert((method.r#static, name), FactoryDecl {
                        is_async: method.value.r#async, is_generator: method.value.generator,
                        linear_ret: None, flow_body: Some(flow_body), return_exprs, params, rest_param, return_type_hint,
                    });
                }
                _ => {}
            }
        }
        self.classes.insert(class_span, decl);
    }

    pub(super) fn record_class_field_write(
        &mut self,
        target: &AssignmentTarget<'_>,
        rhs: &Expression<'_>,
        op: ObjectWriteOp,
    ) -> bool {
        let ctx = self.current_class_ctx();
        let value = super::ir::lower_expr_in_class(rhs, self.imports, self.bindings, &self.types, ctx);
        let reaching = self.reaching_ir_for_expr(rhs);
        let write = ClassFieldWrite {
            value: Some(value),
            reaching,
            unsafe_op: op == ObjectWriteOp::Unsafe,
        };
        if let Some((object, name)) = private_target(target) {
            self.push_class_field_write(object, name, true, write);
            return true;
        }
        match target {
            AssignmentTarget::StaticMemberExpression(m) => {
                let name = m.property.name.as_str().to_owned();
                self.push_class_field_write(&m.object, name, false, write)
            }
            AssignmentTarget::ComputedMemberExpression(m) => {
                if let Some(name) = static_member_key(&m.expression) {
                    self.push_class_field_write(&m.object, name, false, write)
                } else {
                    self.invalidate_class_ts_private(&m.object);
                    false
                }
            }
            _ => false,
        }
    }

    fn push_class_field_write(
        &mut self,
        object: &Expression<'_>,
        name: String,
        is_private_ident: bool,
        write: ClassFieldWrite,
    ) -> bool {
        match unwrap_keep_non_null(object) {
            Expression::ThisExpression(_) => {
                if let Some((class_span, is_static)) = self.current_class_ctx() {
                    if let Some(cls) = self.classes.get_mut(&class_span) {
                        if let Some(field) = cls.fields.get_mut(&(is_static, name)) {
                            field.writes.push(write);
                            return true;
                        }
                    }
                }
                false
            }
            Expression::Identifier(id) => {
                if let Some(&bid) = self.bindings.get(&id.span.start) {
                    self.class_ref_writes
                        .entry(bid)
                        .or_default()
                        .push((name, is_private_ident, write));
                }
                false
            }
            // `#x` on a call result, element or `obj!` can be any instance.
            _ if is_private_ident => {
                self.loose_private_writes.push((name, write));
                false
            }
            _ => false,
        }
    }

    pub(super) fn invalidate_class_ts_private(&mut self, object: &Expression<'_>) {
        match unwrap_keep_non_null(object) {
            Expression::ThisExpression(_) => {
                if let Some((class_span, _)) = self.current_class_ctx() {
                    if let Some(cls) = self.classes.get_mut(&class_span) {
                        cls.ts_private_invalidated = true;
                    }
                }
            }
            Expression::Identifier(id) => {
                if let Some(&bid) = self.bindings.get(&id.span.start) {
                    self.class_ref_invalidated.insert(bid);
                }
            }
            _ => {}
        }
    }
}

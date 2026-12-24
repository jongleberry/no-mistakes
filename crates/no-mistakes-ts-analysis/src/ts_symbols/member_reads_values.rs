impl MemberReadVisitor<'_> {
    fn held(&self, local: &str) -> Vec<MemberRead> {
        self.bindings.get(local).cloned().unwrap_or_default()
    }

    /// The module values that `expr` may be or hold, each with the path read
    /// from it.
    fn modules(&self, expr: &Expression<'_>) -> Vec<MemberRead> {
        match expr.get_inner_expression() {
            Expression::Identifier(id) => self.held(id.name.as_str()),
            Expression::ThisExpression(_) => self.held("this"),
            Expression::StaticMemberExpression(member) => {
                members(&self.modules(&member.object), Some(member.property.name.as_str()))
            }
            Expression::ComputedMemberExpression(member) => members(
                &self.modules(&member.object),
                static_string_expr(&member.expression).as_deref(),
            ),
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::StaticMemberExpression(member) => {
                    members(&self.modules(&member.object), Some(member.property.name.as_str()))
                }
                _ => Vec::new(),
            },
            Expression::ObjectExpression(object) => {
                object.properties.iter().flat_map(|property| self.property_modules(property)).collect()
            }
            Expression::ConditionalExpression(either) => {
                chosen(self.modules(&either.consequent), self.modules(&either.alternate))
            }
            Expression::LogicalExpression(either) => {
                chosen(self.modules(&either.left), self.modules(&either.right))
            }
            Expression::AssignmentExpression(assign) => self.modules(&assign.right),
            Expression::AwaitExpression(expr) => imported_module(&expr.argument),
            Expression::CallExpression(call) if is_object_assign(call) => {
                self.argument_modules(&call.arguments)
            }
            call => require_call_specifier(call)
                .filter(|_| self.require)
                .map(|source| MemberRead::whole(source, true))
                .into_iter()
                .collect(),
        }
    }

    fn argument_modules(&self, arguments: &[Argument<'_>]) -> Vec<MemberRead> {
        let values = arguments.iter().filter_map(Argument::as_expression);
        values.flat_map(|value| self.modules(value)).collect()
    }

    fn property_modules(&self, property: &ObjectPropertyKind<'_>) -> Vec<MemberRead> {
        let (key, value) = match property {
            ObjectPropertyKind::SpreadProperty(spread) => return self.modules(&spread.argument),
            ObjectPropertyKind::ObjectProperty(property) => (&property.key, &property.value),
            ObjectPropertyKind::MethodProperty(_) => return Vec::new(),
        };
        let Some(key) = property_key_name(key) else {
            return Vec::new();
        };
        self.modules(value).into_iter().map(|module| module.held_by(&key)).collect()
    }

    /// The modules that an exported value passes on, also through a call such as
    /// `Object.freeze({ ...posts })`.
    fn exported_modules(&self, expr: &Expression<'_>) -> Vec<MemberRead> {
        match expr.get_inner_expression() {
            Expression::AssignmentExpression(assign) => self.exported_modules(&assign.right),
            Expression::CallExpression(call) if require_call_specifier(expr).is_none() => call
                .arguments
                .iter()
                .filter_map(Argument::as_expression)
                .flat_map(|argument| self.exported_modules(argument))
                .collect(),
            value => self.modules(value),
        }
    }

    fn pass_on(&mut self, name: Option<&str>, value: &Expression<'_>) {
        let modules = self.exported_modules(value).into_iter();
        self.passed_on.extend(modules.map(|module| match name {
            Some(name) => module.held_by(name),
            None => module,
        }));
    }

    /// `module.exports = value` and `exports.name = value`.
    fn pass_on_assigned(&mut self, assign: &AssignmentExpression<'_>) {
        match classify_cjs_target(&assign.left, self.shadowed) {
            Some(CjsExportTarget::ModuleRoot) => self.pass_on(None, &assign.right),
            Some(CjsExportTarget::ModuleNamed(name) | CjsExportTarget::ExportsNamed(name)) => {
                self.pass_on(Some(&name), &assign.right);
            }
            _ => {}
        }
    }

    /// `Object.assign(module.exports, posts)` and other calls that fill it.
    fn pass_on_arguments(&mut self, call: &CallExpression<'_>) {
        let shadowed = self.shadowed;
        let is_root = |argument: &Argument<'_>| {
            argument.as_expression().is_some_and(|expr| is_active_cjs_root_expr(expr, shadowed, false))
        };
        if call.arguments.iter().any(is_root) {
            for argument in call.arguments.iter().filter_map(Argument::as_expression) {
                self.pass_on(None, argument);
            }
        }
    }

    fn jsx_modules(&self, object: &JSXMemberExpressionObject<'_>) -> Vec<MemberRead> {
        match object {
            JSXMemberExpressionObject::IdentifierReference(id) => self.held(id.name.as_str()),
            JSXMemberExpressionObject::MemberExpression(member) => {
                members(&self.jsx_modules(&member.object), Some(member.property.name.as_str()))
            }
            JSXMemberExpressionObject::ThisExpression(_) => self.held("this"),
        }
    }
}

/// `Object.assign(…)`, which returns its first argument with the others in it. It
/// is the only call that `modules` follows.
fn is_object_assign(call: &CallExpression<'_>) -> bool {
    matches!(call.callee.get_inner_expression(), Expression::StaticMemberExpression(member)
        if member.property.name == "assign" && is_unshadowed_ident(&member.object, "Object", false))
}

/// The local that an assignment to a member of `expr` fills.
fn holder<'e>(expr: &'e Expression<'_>) -> Option<&'e str> {
    match expr.get_inner_expression() {
        Expression::Identifier(id) => Some(id.name.as_str()),
        Expression::ThisExpression(_) => Some("this"),
        _ => None,
    }
}

/// The module of `import("./x")`, without what its promise resolves through.
fn imported_module(expr: &Expression<'_>) -> Vec<MemberRead> {
    let Expression::ImportExpression(import) = expr.get_inner_expression() else {
        return Vec::new();
    };
    static_string_expr(&import.source)
        .map(|source| MemberRead::whole(source, false))
        .into_iter()
        .collect()
}

/// A choice between modules, such as the config of one environment, gives them
/// the same names on purpose. Only what both sides hold is read.
fn chosen(first: Vec<MemberRead>, second: Vec<MemberRead>) -> Vec<MemberRead> {
    match (first.is_empty(), second.is_empty()) {
        (true, _) => second,
        (_, true) => first,
        _ => first.into_iter().filter(|module| second.contains(module)).collect(),
    }
}

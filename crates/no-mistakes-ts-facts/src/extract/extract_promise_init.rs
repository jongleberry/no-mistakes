fn bigint_literal_is_nonzero(raw: &str) -> bool {
    let digits = raw
        .strip_prefix("0x")
        .or_else(|| raw.strip_prefix("0X"))
        .or_else(|| raw.strip_prefix("0b"))
        .or_else(|| raw.strip_prefix("0B"))
        .or_else(|| raw.strip_prefix("0o"))
        .or_else(|| raw.strip_prefix("0O"))
        .unwrap_or(raw);
    !digits.chars().all(|ch| ch == '0' || ch == '_')
}

impl ImportCollector {
    fn is_top_level_scope(&self) -> bool {
        self.function_stack.is_empty() && self.current_function_id().is_none()
    }

    fn is_unconditional_top_level(&self, start: u32) -> bool {
        self.is_top_level_scope()
            && !self.conditional_execution
            && !self.receiver_write_is_conditional
            && self.repeat_depth == 0
            && self
                .unreachable_value_binding_after
                .is_none_or(|cutoff| start < cutoff)
    }

    fn note_top_level_await(&mut self, end: u32, unconditional: bool) {
        if !self.collect_value_flow { return; }
        if let Some(id) = self.current_function_id() {
            let at = self.value_flow.callbacks.first_await_end.entry(id).or_insert(end);
            *at = (*at).min(end);
            // An optional suspension still permits a synchronous write.
            if !self.conditional_execution && !self.receiver_write_is_conditional && self.repeat_depth == 0 {
                self.value_flow.callbacks.suspended_installers.insert(id);
            }
        }
        if !self.is_top_level_scope() {
            return;
        }
        let info = &mut self.value_flow.callbacks.promise_resolve;
        info.first_top_level_await = Some(
            info.first_top_level_await
                .map_or(end, |prev| prev.min(end)),
        );
        if unconditional {
            info.unconditional_top_level_await_end = Some(
                info.unconditional_top_level_await_end
                    .map_or(end, |prev| prev.min(end)),
            );
        }
    }

    fn note_top_level_for_await(&mut self, statement: &oxc_ast::ast::ForOfStatement<'_>) {
        if statement.r#await {
            self.note_interruption(statement.span.start);
            let unconditional = self.is_unconditional_top_level(statement.span.start);
            self.note_top_level_await(statement.right.span().end, unconditional);
        }
    }

    fn record_promise_resolve_write(&mut self, offset: u32) {
        let top_level = self.is_top_level_scope();
        if let Some(id) = self.current_function_id() {
            let callbacks = &mut self.value_flow.callbacks;
            if !callbacks.suspended_installers.contains(&id) {
                callbacks.promise_writers.insert(id);
            }
        }
        let info = &mut self.value_flow.callbacks.promise_resolve;
        info.any = true;
        if !top_level {
            info.in_callable = true;
        } else if info
            .unconditional_top_level_await_end
            .is_some_and(|end| offset >= end)
        {
            info.post_await_top_level = true;
        } else {
            info.sync_top_level = true;
        }
    }

    fn finish_promise_init_facts(&mut self, program: &Program<'_>) {
        if !self.collect_value_flow {
            return;
        }
        self.value_flow.callbacks.promise_resolve.has_top_level_exec =
            module_has_top_level_exec(program);
        collect_startup_import_calls(program, &mut self.value_flow.callbacks.startup_import_calls);
        for statement in &program.body {
            if let Statement::VariableDeclaration(decl) = statement {
                if decl.kind == VariableDeclarationKind::AwaitUsing {
                    self.note_top_level_await(decl.span.end, false);
                }
            }
        }
    }
}

fn module_has_top_level_exec(program: &Program<'_>) -> bool {
    let arrows = startup_arrows(program);
    !program.body.iter().all(|stmt| is_pure_top_level_statement(stmt)
        || passive_startup(stmt) || passive_registry(stmt, &arrows))
}

fn is_pure_top_level_statement(statement: &Statement<'_>) -> bool {
    match statement {
        Statement::ImportDeclaration(_)
        | Statement::ExportAllDeclaration(_)
        | Statement::ExportNamedDeclaration(_)
        | Statement::ExportFromDeclaration(_)
        | Statement::FunctionDeclaration(_)
        | Statement::TSTypeAliasDeclaration(_)
        | Statement::TSInterfaceDeclaration(_)
        | Statement::EmptyStatement(_) => true,
        Statement::ExportDeclaration(export) => is_pure_declaration(&export.declaration),
        Statement::ExportDefaultDeclaration(export) => is_pure_export_default(&export.declaration),
        Statement::ClassDeclaration(class) => is_pure_class(class),
        Statement::VariableDeclaration(decl) => is_pure_variable_declaration(decl),
        _ => false,
    }
}

fn is_pure_declaration(declaration: &Declaration<'_>) -> bool {
    match declaration {
        Declaration::FunctionDeclaration(_)
        | Declaration::TSTypeAliasDeclaration(_)
        | Declaration::TSInterfaceDeclaration(_) => true,
        Declaration::ClassDeclaration(class) => is_pure_class(class),
        Declaration::VariableDeclaration(decl) => is_pure_variable_declaration(decl),
        _ => false,
    }
}

fn is_pure_variable_declaration(decl: &VariableDeclaration<'_>) -> bool {
    !matches!(
        decl.kind,
        VariableDeclarationKind::Using | VariableDeclarationKind::AwaitUsing
    ) && decl.declarations.iter().all(|declarator| {
        matches!(declarator.id, BindingPattern::BindingIdentifier(_))
            && declarator.init.as_ref().is_none_or(is_pure_initializer)
    })
}

fn is_pure_export_default(kind: &ExportDefaultDeclarationKind<'_>) -> bool {
    match kind {
        ExportDefaultDeclarationKind::FunctionDeclaration(_)
        | ExportDefaultDeclarationKind::TSInterfaceDeclaration(_) => true,
        ExportDefaultDeclarationKind::ClassDeclaration(class) => is_pure_class(class),
        other => other.as_expression().is_some_and(is_pure_initializer),
    }
}

fn is_pure_class(class: &Class<'_>) -> bool {
    class.decorators.is_empty()
        && class.heritage.is_none()
        && class.body.body.iter().all(|element| match element {
            ClassElement::MethodDefinition(method) => {
                !method.key.is_computed() && method.decorators.is_empty()
            }
            ClassElement::PropertyDefinition(prop) => {
                !prop.key.is_computed()
                    && prop.decorators.is_empty()
                    && (!prop.r#static || prop.value.as_ref().is_none_or(is_pure_initializer))
            }
            _ => false,
        })
}

fn is_pure_initializer(expression: &Expression<'_>) -> bool {
    match crate::syntax_helpers::unwrap_ts_wrappers(expression) {
        Expression::ArrowFunctionExpression(_)
        | Expression::FunctionExpression(_)
        | Expression::BooleanLiteral(_)
        | Expression::NumericLiteral(_)
        | Expression::StringLiteral(_)
        | Expression::NullLiteral(_)
        | Expression::BigIntLiteral(_)
        | Expression::RegExpLiteral(_) => true,
        Expression::TemplateLiteral(template) => template.expressions.is_empty(),
        Expression::ClassExpression(class) => is_pure_class(class),
        Expression::ObjectExpression(object) => object.properties.iter().all(|prop| match prop {
            ObjectPropertyKind::ObjectProperty(p) => {
                !p.key.is_computed() && is_pure_initializer(&p.value)
            }
            ObjectPropertyKind::MethodProperty(m) => {
                !m.key.is_computed() && m.kind == ObjectMethodKind::Method
            }
            ObjectPropertyKind::SpreadProperty(_) => false,
        }),
        Expression::ArrayExpression(array) => array.elements.iter().all(|elem| {
            !matches!(elem, oxc_ast::ast::ArrayExpressionElement::SpreadElement(_))
                && elem.as_expression().is_none_or(is_pure_initializer)
        }),
        _ => false,
    }
}

include!("promise_startup_calls.rs");

use super::naming::is_anonymous_callable_or_class;
use super::{property_key_name, Collector};
use oxc_ast::ast::{
    ArrowFunctionExpression, BindingPattern, Class, ExportDefaultDeclaration,
    ExportDefaultDeclarationKind, Function, MethodDefinition, MethodDefinitionKind,
    ObjectMethodKind, ObjectMethodProperty, ObjectProperty, PropertyDefinition,
    TSNamespaceDeclaration, VariableDeclarator,
};
use oxc_ast::ast::{ConditionalExpression, IfStatement, SwitchCase, SwitchStatement};
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;

impl Collector<'_, '_> {
    // Only unnamed classes use the enclosing branches. Inserting other classes or
    // changing a method body must not renumber a baseline declaration.
    fn anonymous_class_name(&self) -> String {
        let mut name = String::from("<class>");
        for (kind, test) in &self.branches {
            let condition = test
                .map(|expr| super::condition::key(expr, self.source, self.comments))
                .unwrap_or_default();
            name.push_str(&format!("@{kind}({condition})"));
        }
        name
    }
}

impl<'a> Visit<'a> for Collector<'_, 'a> {
    fn visit_if_statement(&mut self, it: &IfStatement<'a>) {
        self.visit_expression(&it.test);
        self.branches.push(("if", Some(self.alloc(&it.test))));
        self.visit_statement(&it.consequent);
        self.branches.pop();
        if let Some(other) = &it.alternate {
            self.branches.push(("else", Some(self.alloc(&it.test))));
            self.visit_statement(other);
            self.branches.pop();
        }
    }

    fn visit_conditional_expression(&mut self, it: &ConditionalExpression<'a>) {
        self.visit_expression(&it.test);
        self.branches.push(("then", Some(self.alloc(&it.test))));
        self.visit_expression(&it.consequent);
        self.branches.pop();
        self.branches
            .push(("otherwise", Some(self.alloc(&it.test))));
        self.visit_expression(&it.alternate);
        self.branches.pop();
    }

    fn visit_switch_statement(&mut self, it: &SwitchStatement<'a>) {
        self.visit_expression(&it.discriminant);
        self.branches
            .push(("switch", Some(self.alloc(&it.discriminant))));
        self.visit_switch_cases(&it.cases);
        self.branches.pop();
    }

    fn visit_switch_case(&mut self, it: &SwitchCase<'a>) {
        if let Some(test) = &it.test {
            self.visit_expression(test);
            self.branches.push(("case", Some(self.alloc(test))));
        } else {
            self.branches.push(("default", None));
        }
        self.visit_statements(&it.consequent);
        self.branches.pop();
    }

    fn visit_export_default_declaration(&mut self, it: &ExportDefaultDeclaration<'a>) {
        let anonymous = match &it.declaration {
            ExportDefaultDeclarationKind::ClassDeclaration(class) => class.id.is_none(),
            ExportDefaultDeclarationKind::FunctionDeclaration(func) => func.id.is_none(),
            decl => decl
                .as_expression()
                .is_some_and(is_anonymous_callable_or_class),
        };
        if anonymous {
            self.pending_name = Some("default".to_owned());
            walk::walk_export_default_declaration(self, it);
            self.pending_name = None;
        } else {
            walk::walk_export_default_declaration(self, it);
        }
    }

    fn visit_ts_namespace_declaration(&mut self, it: &TSNamespaceDeclaration<'a>) {
        self.with_scope(Some(it.id.name.as_str().to_owned()), |this| {
            walk::walk_ts_namespace_declaration(this, it);
        });
    }

    fn visit_class(&mut self, it: &Class<'a>) {
        let name = it
            .id
            .as_ref()
            .map(|id| id.name.as_str().to_owned())
            .or_else(|| self.pending_name.take())
            .unwrap_or_else(|| self.anonymous_class_name());
        self.with_scope(Some(name), |this| walk::walk_class(this, it));
    }

    fn visit_variable_declarator(&mut self, it: &VariableDeclarator<'a>) {
        walk::walk_binding_pattern(self, &it.id);
        let Some(init) = it.init.as_ref() else { return };
        let name = match &it.id {
            BindingPattern::BindingIdentifier(id) => Some(id.name.as_str().to_owned()),
            _ => None,
        };
        self.walk_named(name, init);
    }

    fn visit_object_property(&mut self, it: &ObjectProperty<'a>) {
        walk::walk_property_key(self, &it.key);
        self.walk_named(property_key_name(&it.key, self.source), &it.value);
    }

    fn visit_property_definition(&mut self, it: &PropertyDefinition<'a>) {
        walk::walk_property_key(self, &it.key);
        if let Some(value) = it.value.as_ref() {
            self.walk_named(property_key_name(&it.key, self.source), value);
        }
    }

    fn visit_object_method_property(&mut self, it: &ObjectMethodProperty<'a>) {
        if let Some(body) = it.value.body.as_ref() {
            let kind = match it.kind {
                ObjectMethodKind::Get => Some("get"),
                ObjectMethodKind::Set => Some("set"),
                _ => None,
            };
            self.member(kind, &it.key, (it.span.start, it.span.end), body);
        }
    }

    fn visit_method_definition(&mut self, it: &MethodDefinition<'a>) {
        if let Some(body) = it.value.body.as_ref() {
            let kind = match it.kind {
                MethodDefinitionKind::Get => Some("get"),
                MethodDefinitionKind::Set => Some("set"),
                _ => None,
            };
            self.member(kind, &it.key, (it.key.span().start, it.span.end), body);
        }
    }

    fn visit_function(&mut self, it: &Function<'a>, _flags: oxc_syntax::scope::ScopeFlags) {
        let Some(body) = it.body.as_ref() else { return };
        let local = it
            .id
            .as_ref()
            .map(|id| id.name.as_str().to_owned())
            .or_else(|| self.pending_name.take());
        match local {
            Some(local) => self.record(local, it.span.start, it.span.end, |this| {
                walk::walk_function_body(this, body);
            }),
            None => walk::walk_function_body(self, body),
        }
    }

    fn visit_arrow_function_expression(&mut self, it: &ArrowFunctionExpression<'a>) {
        match self.pending_name.take() {
            Some(local) => self.record(local, it.span.start, it.span.end, |this| {
                walk::walk_arrow_function_expression(this, it);
            }),
            None => walk::walk_arrow_function_expression(self, it),
        }
    }
}

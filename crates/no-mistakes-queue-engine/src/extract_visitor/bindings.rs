#[path = "queue_value.rs"]
mod queue_value;
use queue_value::Bound;

use super::QueueVisitor;
use crate::extract_helpers::{binding_name, literal_expr, static_string};
use crate::extract_job_id;
use no_mistakes_ts_facts::ast::js_literal;
use no_mistakes_ts_facts::syntax_helpers::static_property_key_name;
use oxc_ast::ast::{Argument, Expression, ObjectPropertyKind, VariableDeclarator};
use oxc_ast_visit::walk;

impl<'a> QueueVisitor<'a> {
    pub(super) fn note_const_declaration(&mut self, decl: &oxc_ast::ast::VariableDeclaration<'a>) {
        self.requires.register(decl);
        let previous = self.binding_is_const;
        self.binding_is_const = decl.kind == oxc_ast::ast::VariableDeclarationKind::Const;
        self.note_wait_aliases(decl);
        super::super::extract_factory::visit_variable_declaration(self, decl);
        self.binding_is_const = previous;
    }

    pub(super) fn note_variable(&mut self, decl: &VariableDeclarator<'a>) {
        let Some(name) = binding_name(&decl.id) else {
            walk::walk_variable_declarator(self, decl);
            return;
        };
        let declaration = decl.span.end.saturating_sub(1);
        // A reassigned receiver or name cannot establish a definite send.
        let stable = self.binding_is_const || !self.object_bindings.is_mutated(declaration);
        if let Some(init) = decl.init.as_ref().filter(|_| stable) {
            if let Some(value) = static_string(init) {
                self.const_strings.insert(name.clone(), value);
            } else if self.binding_is_const {
                if let Expression::Identifier(id) = init.get_inner_expression() {
                    if let Some(value) = self.const_strings.get(id.name.as_str()).cloned() {
                        self.const_strings.insert(name.clone(), value);
                    } else if let Some(imported) =
                        self.facts.string_imports.get(id.name.as_str()).cloned()
                    {
                        self.facts.string_imports.insert(name.clone(), imported);
                    }
                }
            }
            if self.binding_is_const {
                let value = crate::extract_priority::const_nonnegative_integer(
                    init,
                    &self.facts.const_numbers,
                );
                if let Some(value) = value {
                    self.facts.const_numbers.insert(name.clone(), value);
                }
            }
        }
        if self.binding_is_const
            && decl
                .init
                .as_ref()
                .is_some_and(|init| self.is_builtin_non_queue_init(init))
        {
            self.non_queue_declarations.insert(declaration);
        }
        if let Some(init) = &decl.init {
            if self.function_stack.is_empty() {
                crate::job_options::note_factory_variable(self, &name, init);
            }
            if let Expression::NewExpression(new_expr) = init {
                if self.is_queue_constructor(&new_expr.callee) {
                    self.fields.claimed.insert(new_expr.span.start);
                }
            }
            if stable {
                match self.bind_queue_value(&name, declaration, init) {
                    Bound::Queue => extract_job_id::note_queue_binding(self, &decl.id),
                    Bound::Flow => extract_job_id::note_flow_binding(self, &decl.id),
                    Bound::None => {}
                }
            }
        }
        super::super::extract_worker_rate_limit::note_variable(self, decl);
        walk::walk_variable_declarator(self, decl);
    }
}

impl QueueVisitor<'_> {
    pub(super) fn is_builtin_non_queue_init(&self, expr: &Expression<'_>) -> bool {
        match expr.get_inner_expression() {
            Expression::NewExpression(new_expr) => {
                let Expression::Identifier(id) = new_expr.callee.get_inner_expression() else {
                    return false;
                };
                let name = id.name.as_str();
                matches!(
                    name,
                    "Set"
                        | "Map"
                        | "WeakSet"
                        | "WeakMap"
                        | "Headers"
                        | "URLSearchParams"
                        | "FormData"
                        | "Array"
                        | "Date"
                        | "RegExp"
                ) && !self.facts.imports.iter().any(|imp| imp.local == name)
                    && !self.namespace_imports.contains_key(name)
                    && self.lexical_binding(name, id.span.start).is_none()
            }
            Expression::ObjectExpression(object) => object.properties.iter().any(|property| {
                matches!(property, ObjectPropertyKind::MethodProperty(prop)
                    if static_property_key_name(&prop.key).is_some_and(|key| key == "add"))
            }),
            Expression::ArrayExpression(_)
            | Expression::StringLiteral(_)
            | Expression::NumericLiteral(_)
            | Expression::BooleanLiteral(_)
            | Expression::NullLiteral(_)
            | Expression::BigIntLiteral(_)
            | Expression::RegExpLiteral(_)
            | Expression::TemplateLiteral(_)
            | Expression::FunctionExpression(_)
            | Expression::ArrowFunctionExpression(_) => true,
            _ => false,
        }
    }

    pub fn literal_arg(&self, arg: &Argument<'_>) -> Option<String> {
        match arg {
            Argument::StringLiteral(value) => Some(js_literal(value).into_owned()),
            Argument::Identifier(id) => self.const_strings.get(id.name.as_str()).cloned(),
            _ => arg
                .as_expression()
                .and_then(|expr| literal_expr(expr, &self.const_strings)),
        }
    }
}

//! The uses of names that may be `const` objects, and what repeats them.

use super::{Declared, Found};
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrowFunctionExpression, BlockStatement, CallExpression, Class, DoWhileStatement,
    ExportDeclaration, Expression, ForInStatement, ForOfStatement, ForStatement, Function,
    FunctionBody, IdentifierReference, MemberExpression, ObjectPropertyKind,
    SimpleAssignmentTarget, StaticBlock, SwitchStatement, TSType, UnaryExpression, UnaryOperator,
    VariableDeclaration, VariableDeclarationKind, WhileStatement,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::Span;
use oxc_syntax::scope::ScopeFlags;

#[derive(Default)]
pub(super) struct Scan<'a> {
    block: Span,
    /// The innermost loop, function or class.
    repeated: Span,
    exporting: bool,
    pub declared: Vec<Declared<'a>>,
    pub uses: FxHashMap<&'a str, Vec<Found>>,
    pub changed: FxHashMap<&'a str, Vec<u32>>,
}

impl<'a> Scan<'a> {
    pub(super) fn of(program: Span) -> Self {
        Self {
            block: program,
            repeated: program,
            ..Self::default()
        }
    }

    fn used(&mut self, id: &IdentifierReference<'a>, given: bool) {
        self.uses.entry(id.name.as_str()).or_default().push(Found {
            start: id.span.start,
            repeated: self.repeated,
            given,
        });
    }

    fn change(&mut self, member: Option<&MemberExpression<'a>>) {
        let object = member.map(|member| unwrap_ts_wrappers(member.object()));
        if let Some(Expression::Identifier(id)) = object {
            let starts = self.changed.entry(id.name.as_str()).or_default();
            starts.push(id.span.start);
        }
    }

    fn in_block(&mut self, span: Span, visit: impl FnOnce(&mut Self)) {
        let outer = std::mem::replace(&mut self.block, span);
        visit(self);
        self.block = outer;
    }

    fn repeat(&mut self, span: Span, visit: impl FnOnce(&mut Self)) {
        let outer = std::mem::replace(&mut self.repeated, span);
        visit(self);
        self.repeated = outer;
    }
}

impl<'a> Visit<'a> for Scan<'a> {
    fn visit_ts_type(&mut self, _: &TSType<'a>) {}

    fn visit_export_declaration(&mut self, export: &ExportDeclaration<'a>) {
        self.exporting = matches!(
            export.declaration,
            oxc_ast::ast::Declaration::VariableDeclaration(_)
        );
        walk::walk_export_declaration(self, export);
        self.exporting = false;
    }

    fn visit_variable_declaration(&mut self, declaration: &VariableDeclaration<'a>) {
        let exported = std::mem::take(&mut self.exporting);
        for declarator in &declaration.declarations {
            let object = matches!(
                declarator.init.as_ref().map(unwrap_ts_wrappers),
                Some(Expression::ObjectExpression(_))
            );
            if let (Some(id), true) = (declarator.id.get_binding_identifier(), object) {
                if declaration.kind == VariableDeclarationKind::Const {
                    self.declared.push(Declared {
                        name: id.name.as_str(),
                        start: id.span.start,
                        block: self.block,
                        exported,
                    });
                }
            }
        }
        walk::walk_variable_declaration(self, declaration);
    }

    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        self.used(id, true);
    }

    // `{ ...last }` reads the properties and keeps no hold of the object.
    fn visit_object_property_kind(&mut self, property: &ObjectPropertyKind<'a>) {
        if let ObjectPropertyKind::SpreadProperty(spread) = property {
            if let Expression::Identifier(id) = unwrap_ts_wrappers(&spread.argument) {
                return self.used(id, false);
            }
        }
        walk::walk_object_property_kind(self, property);
    }

    fn visit_member_expression(&mut self, member: &MemberExpression<'a>) {
        if let Expression::Identifier(id) = unwrap_ts_wrappers(member.object()) {
            self.used(id, false);
            if let MemberExpression::ComputedMemberExpression(computed) = member {
                self.visit_expression(&computed.expression);
            }
            return;
        }
        walk::walk_member_expression(self, member);
    }

    // `last.reset()` gets the object as `this`.
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Some(member) = call.callee.get_member_expr() {
            if let Expression::Identifier(id) = unwrap_ts_wrappers(member.object()) {
                self.used(id, true);
            }
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
        let wrapped = target.get_expression().map(unwrap_ts_wrappers);
        self.change(
            target
                .as_member_expression()
                .or_else(|| wrapped.and_then(Expression::get_member_expr)),
        );
        walk::walk_simple_assignment_target(self, target);
    }

    fn visit_unary_expression(&mut self, unary: &UnaryExpression<'a>) {
        if unary.operator == UnaryOperator::Delete {
            self.change(unwrap_ts_wrappers(&unary.argument).get_member_expr());
        }
        walk::walk_unary_expression(self, unary);
    }

    fn visit_block_statement(&mut self, it: &BlockStatement<'a>) {
        self.in_block(it.span, |scan| walk::walk_block_statement(scan, it));
    }
    fn visit_function_body(&mut self, it: &FunctionBody<'a>) {
        self.in_block(it.span, |scan| walk::walk_function_body(scan, it));
    }
    fn visit_static_block(&mut self, it: &StaticBlock<'a>) {
        self.in_block(it.span, |scan| walk::walk_static_block(scan, it));
    }
    fn visit_switch_statement(&mut self, it: &SwitchStatement<'a>) {
        self.in_block(it.span, |scan| walk::walk_switch_statement(scan, it));
    }

    fn visit_function(&mut self, it: &Function<'a>, flags: ScopeFlags) {
        self.repeat(it.span, |scan| walk::walk_function(scan, it, flags));
    }
    fn visit_arrow_function_expression(&mut self, it: &ArrowFunctionExpression<'a>) {
        self.repeat(it.span, |scan| {
            walk::walk_arrow_function_expression(scan, it);
        });
    }
    fn visit_class(&mut self, it: &Class<'a>) {
        self.repeat(it.span, |scan| walk::walk_class(scan, it));
    }
    fn visit_for_statement(&mut self, it: &ForStatement<'a>) {
        self.repeat(it.span, |scan| walk::walk_for_statement(scan, it));
    }
    fn visit_for_in_statement(&mut self, it: &ForInStatement<'a>) {
        self.repeat(it.span, |scan| walk::walk_for_in_statement(scan, it));
    }
    fn visit_for_of_statement(&mut self, it: &ForOfStatement<'a>) {
        self.repeat(it.span, |scan| walk::walk_for_of_statement(scan, it));
    }
    fn visit_while_statement(&mut self, it: &WhileStatement<'a>) {
        self.repeat(it.span, |scan| walk::walk_while_statement(scan, it));
    }
    fn visit_do_while_statement(&mut self, it: &DoWhileStatement<'a>) {
        self.repeat(it.span, |scan| walk::walk_do_while_statement(scan, it));
    }
}

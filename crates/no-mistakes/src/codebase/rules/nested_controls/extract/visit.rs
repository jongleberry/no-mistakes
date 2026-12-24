//! The walk over one file.

use super::bindings::symbol;
use super::props::{self, ChildrenProp};
use super::Collector;
use oxc_ast::ast::{
    CallExpression, ConditionalExpression, ExportNamedDeclaration, Expression, IdentifierReference,
    IfStatement, ImportExpression, JSXAttributeItem, JSXElement, JSXFragment, LogicalExpression,
    StaticMemberExpression, UnaryExpression, UnaryOperator, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};

impl<'a> Visit<'a> for Collector<'_> {
    fn visit_jsx_element(&mut self, element: &JSXElement<'a>) {
        let opening = &element.opening_element;
        let ancestor = self.ancestor.take();
        let tag = props::tag_name(opening);
        // SVG and MathML use a different native element namespace.
        if matches!(tag, Some("svg" | "math")) {
            self.ancestor = ancestor;
            return;
        }
        let control = props::classify_control(tag, opening);
        let reported_opening = self.check_nested(opening.span.start, tag, control, ancestor);
        let used = self.component_use(opening, ancestor);
        let through = props::is_allowed_wrapper(tag)
            .then(|| props::next_ancestor(control, ancestor))
            .flatten()
            .or(used);
        let has_children = props::has_effective_jsx_children(&element.children);
        let mut handled_children_attr = None;
        if let Some(outer) = through.filter(|_| !has_children) {
            match props::children_prop(opening) {
                ChildrenProp::Absent => {}
                ChildrenProp::Spread(spread) => {
                    self.spread_children(opening.span.start, spread, outer, reported_opening);
                }
                ChildrenProp::Attribute(index, attr) => {
                    handled_children_attr = Some(index);
                    self.children_attribute(attr, through);
                }
            }
        }
        for (index, item) in opening.attributes.iter().enumerate() {
            // A spread of `props` is judged above, or JSX children override it.
            let spent = matches!(item, JSXAttributeItem::SpreadAttribute(spread)
                if (has_children || through.is_some()) && self.carries(&spread.argument));
            if handled_children_attr != Some(index) && !spent {
                self.ancestor = None;
                self.visit_jsx_attribute_item(item);
            }
        }
        self.children(&element.children, through);
        self.ancestor = ancestor;
    }

    fn visit_jsx_fragment(&mut self, fragment: &JSXFragment<'a>) {
        let ancestor = self.ancestor;
        self.children(&fragment.children, ancestor);
        self.ancestor = ancestor;
    }

    fn visit_identifier_reference(&mut self, reference: &IdentifierReference<'a>) {
        self.value_reference(reference);
    }

    fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
        if !self.member_read(&member.object, member.property.name.as_str()) {
            walk::walk_static_member_expression(self, member);
        }
    }

    fn visit_variable_declarator(&mut self, declarator: &VariableDeclarator<'a>) {
        let tracked = self.owner.as_ref().is_some_and(|owner| {
            matches!(&declarator.init, Some(Expression::Identifier(init))
                if owner.own.props.is_some() && symbol(self.scoping, init) == owner.own.props)
                && owner.own.keeps_track(&declarator.id)
        });
        if tracked {
            self.visit_binding_pattern(&declarator.id);
        } else {
            walk::walk_variable_declarator(self, declarator);
        }
    }

    fn visit_if_statement(&mut self, statement: &IfStatement<'a>) {
        self.condition(&statement.test);
        self.visit_statement(&statement.consequent);
        if let Some(alternate) = &statement.alternate {
            self.visit_statement(alternate);
        }
    }

    fn visit_conditional_expression(&mut self, choice: &ConditionalExpression<'a>) {
        self.condition(&choice.test);
        self.visit_expression(&choice.consequent);
        self.visit_expression(&choice.alternate);
    }

    fn visit_logical_expression(&mut self, logical: &LogicalExpression<'a>) {
        self.logical(logical.operator, &logical.left);
        self.visit_expression(&logical.right);
    }

    fn visit_unary_expression(&mut self, unary: &UnaryExpression<'a>) {
        if matches!(
            unary.operator,
            UnaryOperator::LogicalNot | UnaryOperator::Typeof
        ) {
            self.condition(&unary.argument);
        } else {
            walk::walk_unary_expression(self, unary);
        }
    }

    // `export { A }` is followed through the module's exports.
    fn visit_export_named_declaration(&mut self, _: &ExportNamedDeclaration<'a>) {}

    fn visit_import_expression(&mut self, import: &ImportExpression<'a>) {
        self.load(&import.source);
        walk::walk_import_expression(self, import);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if matches!(&call.callee, Expression::Identifier(callee) if callee.name == "require") {
            if let Some(source) = call.arguments.first().and_then(|a| a.as_expression()) {
                self.load(source);
            }
        }
        walk::walk_call_expression(self, call);
    }
}

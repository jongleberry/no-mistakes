//! The walk over one file.

use super::bindings::symbol;
use super::props::{self, Ancestor, ChildrenProp};
use super::{Collector, Item, UnanalyzableReason};
use oxc_ast::ast::{
    CallExpression, ConditionalExpression, ExportNamedDeclaration, Expression, IdentifierReference,
    IfStatement, ImportExpression, JSXAttributeItem, JSXElement, JSXFragment, LogicalExpression,
    StaticMemberExpression, UnaryExpression, UnaryOperator, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};

impl<'a> Visit<'a> for Collector<'_, '_, 'a> {
    fn visit_jsx_element(&mut self, element: &JSXElement<'a>) {
        let opening = &element.opening_element;
        let ancestor = self.ancestor.take();
        let prev_wrapped = self.wrapped_in_control;
        let tag = props::tag_name(opening);
        let control = props::classify_control(tag, opening);
        let mut reported_opening =
            ancestor.is_some_and(|outer| self.check_inner(element, outer, control));
        if matches!(tag, Some("svg" | "math")) {
            self.ancestor = ancestor;
            return;
        }
        let wrapper = props::is_allowed_wrapper(tag);
        let native = wrapper
            .then(|| props::next_ancestor(control, ancestor))
            .flatten();
        if let Some(outer) = native.filter(|_| props::has_inner_html(opening)) {
            let item = Item::Unanalyzable(UnanalyzableReason::InnerHtml);
            self.record(opening.span.start, item, outer);
            reported_opening = true;
        }
        let through = native.or(self.component_use(opening, ancestor));
        let child_wrapped = prev_wrapped
            || (!wrapper
                && matches!(
                    ancestor,
                    Some(Ancestor::Definite(_) | Ancestor::UncertainLink)
                ));
        let has_children = props::has_effective_jsx_children(&element.children);
        let mut handled_children_attr = None;
        let mut spent_wrapped_spread = None;
        if let Some(outer) = through.filter(|_| !has_children) {
            match props::children_prop(opening) {
                ChildrenProp::Absent => {}
                ChildrenProp::Spread(spread) => {
                    self.spread_children(opening.span.start, spread, outer, reported_opening);
                }
                ChildrenProp::Attribute(index, attr) => {
                    handled_children_attr = Some(index);
                    self.wrapped_in_control = child_wrapped;
                    self.children_attribute(attr, through);
                }
            }
        } else if child_wrapped && !has_children {
            match props::children_prop(opening) {
                ChildrenProp::Absent => {}
                ChildrenProp::Spread(spread) => {
                    if self.carries(&spread.argument) {
                        self.mark_wrapped_children(opening.span.start);
                        spent_wrapped_spread = Some(spread.span.start);
                    }
                }
                ChildrenProp::Attribute(index, attr) => {
                    handled_children_attr = Some(index);
                    self.wrapped_in_control = true;
                    self.children_attribute(attr, None);
                }
            }
        }
        for (index, item) in opening.attributes.iter().enumerate() {
            // A spread of `props` is judged above, or JSX children override it.
            let spent = matches!(item, JSXAttributeItem::SpreadAttribute(spread)
                if Some(spread.span.start) == spent_wrapped_spread
                    || ((has_children || through.is_some()) && self.carries(&spread.argument)));
            if handled_children_attr != Some(index) && !spent {
                self.ancestor = None;
                self.wrapped_in_control = false;
                self.visit_jsx_attribute_item(item);
            }
        }
        self.wrapped_in_control = child_wrapped;
        self.children(&element.children, through);
        self.wrapped_in_control = prev_wrapped;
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
        if self.record_require_member(member) {
            return;
        }
        if !self.member_read(&member.object, member.property.name.as_str()) {
            walk::walk_static_member_expression(self, member);
        }
    }

    fn visit_formal_parameter(&mut self, param: &oxc_ast::ast::FormalParameter<'a>) {
        self.parameter(param);
        self.label_parameter(param);
        walk::walk_formal_parameter(self, param);
    }

    fn visit_variable_declarator(&mut self, declarator: &VariableDeclarator<'a>) {
        self.record_require_declarator(declarator);
        if let (oxc_ast::ast::BindingPattern::BindingIdentifier(id), Some(expr)) =
            (&declarator.id, &declarator.init)
        {
            let sym = id.symbol_id();
            if self.scoping.symbol_flags(sym).is_const_variable()
                && self.scoping.symbol_redeclarations(sym).is_empty()
            {
                if self.primitive(expr, None) {
                    self.primitives.insert(sym);
                }
                self.hold_jsx(sym, expr);
                // Only one read: the array cannot have escaped before the map call.
                if self.scoping.get_resolved_reference_ids(sym).len() == 1
                    && !self.facts.exports.contains_key(id.name.as_str())
                    && self.primitive_array(expr)
                {
                    self.arrays.insert(sym);
                }
            }
        }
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

    fn visit_export_named_declaration(&mut self, _: &ExportNamedDeclaration<'a>) {}

    fn visit_import_expression(&mut self, import: &ImportExpression<'a>) {
        self.load_bare(import.span.start, &import.source);
        walk::walk_import_expression(self, import);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.map_label(call);
        self.record_dynamic_then(call);
        if matches!(
            &call.callee,
            Expression::Identifier(callee)
                if callee.name == "require" && symbol(self.scoping, callee).is_none()
        ) {
            if let Some(source) = call.arguments.first().and_then(|a| a.as_expression()) {
                self.load_bare(call.span.start, source);
            }
        }
        walk::walk_call_expression(self, call);
    }
}

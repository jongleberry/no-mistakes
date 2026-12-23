mod bindings;
mod content;
mod facts;
mod lines;
mod module;
mod props;
mod uses;

use bindings::{Names, OwnChildren};
use oxc_ast::ast::{
    JSXAttribute, JSXAttributeValue, JSXChild, JSXElement, JSXExpression, JSXFragment, Program,
};
use oxc_ast_visit::Visit;
use props::{Ancestor, ChildrenProp};

pub(crate) use facts::{Component, Export, FileControls, Item, Target};
pub(crate) use props::{Kind, Location, UnanalyzableReason};

struct Owner {
    name: String,
    own: OwnChildren,
}

struct Collector {
    ancestor: Option<Ancestor>,
    matches: Vec<(u32, Kind)>,
    facts: FileControls,
    names: Names,
    owner: Option<Owner>,
}

pub(super) fn collect(source: &str, program: &Program<'_>) -> FileControls {
    let mut collector = Collector {
        ancestor: None,
        matches: Vec::new(),
        facts: FileControls::default(),
        names: Names::of(program),
        owner: None,
    };
    for statement in &program.body {
        let definition = module::read(statement, &mut collector.facts);
        collector.owner = definition
            .filter(|found| {
                found.name == "default" || found.name.starts_with(|c: char| c.is_uppercase())
            })
            .map(|found| Owner {
                own: OwnChildren::of(found.params, found.body),
                name: found.name,
            });
        collector.visit_statement(statement);
    }
    collector.finish(source)
}

impl Collector {
    fn children_attribute(&mut self, attr: &JSXAttribute<'_>, ancestor: Option<Ancestor>) {
        match &attr.value {
            None | Some(JSXAttributeValue::StringLiteral(_)) => {}
            Some(JSXAttributeValue::Element(el)) => {
                self.ancestor = ancestor;
                self.visit_jsx_element(el);
            }
            Some(JSXAttributeValue::Fragment(frag)) => {
                self.ancestor = ancestor;
                self.visit_jsx_fragment(frag);
            }
            Some(JSXAttributeValue::ExpressionContainer(c)) => {
                self.child_expression(&c.expression, c.span.start, ancestor);
            }
        }
    }

    fn child_expression(
        &mut self,
        expression: &JSXExpression<'_>,
        span_start: u32,
        ancestor: Option<Ancestor>,
    ) {
        if let Some(expression) = expression.as_expression() {
            self.value(expression, span_start, ancestor);
        }
    }

    fn children(&mut self, children: &[JSXChild<'_>], ancestor: Option<Ancestor>) {
        for child in children {
            match child {
                JSXChild::Element(el) => {
                    self.ancestor = ancestor;
                    self.visit_jsx_element(el);
                }
                JSXChild::Fragment(frag) => {
                    self.ancestor = ancestor;
                    self.visit_jsx_fragment(frag);
                }
                JSXChild::Text(_) => {}
                JSXChild::ExpressionContainer(c) => {
                    self.child_expression(&c.expression, c.span.start, ancestor);
                }
                JSXChild::Spread(spread) => {
                    if let Some(outer) = ancestor {
                        let item = Item::Unanalyzable(UnanalyzableReason::ChildSpread);
                        self.record(spread.span.start, item, outer);
                    }
                    self.ancestor = None;
                    self.visit_jsx_spread_child(spread);
                }
            }
        }
    }

    fn check_nested(
        &mut self,
        span_start: u32,
        tag: Option<&str>,
        control: Option<Ancestor>,
        ancestor: Option<Ancestor>,
    ) -> bool {
        let Some(outer) = ancestor else {
            return false;
        };
        let item = match control {
            Some(Ancestor::Definite(inner)) => Item::Control(inner),
            Some(_) => Item::Unanalyzable(UnanalyzableReason::UncertainHref),
            None if !props::is_allowed_wrapper(tag) => {
                let reason = UnanalyzableReason::WrapperTag(tag.map(str::to_owned));
                Item::Unanalyzable(reason)
            }
            None => return false,
        };
        self.record(span_start, item, outer);
        true
    }
}

impl<'a> Visit<'a> for Collector {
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
        let through = props::is_allowed_wrapper(tag)
            .then(|| props::next_ancestor(control, ancestor))
            .flatten()
            .or_else(|| self.component_use(opening, ancestor));
        let mut handled_children_attr = None;
        if let Some(outer) =
            through.filter(|_| !props::has_effective_jsx_children(&element.children))
        {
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
            if handled_children_attr != Some(index) {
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

    fn visit_return_statement(&mut self, statement: &oxc_ast::ast::ReturnStatement<'a>) {
        self.returned_children(statement.argument.as_ref());
        oxc_ast_visit::walk::walk_return_statement(self, statement);
    }
}

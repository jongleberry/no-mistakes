use super::{
    ArrowFunctionBody, ArrowFunctionExpression, Attribute, BindingPattern, Collector, Component,
    Expression, FormalParameters, Function, FunctionBody, JSXChild, JSXElement, Parameter, Site,
    Statement, Tag,
};

impl Collector<'_, '_> {
    pub(super) fn function_component(&mut self, function: &Function<'_>) -> Component {
        let body = function
            .body
            .as_ref()
            .and_then(|body| return_expression(body));
        self.component(&function.params, body)
    }

    pub(super) fn arrow_component(&mut self, function: &ArrowFunctionExpression<'_>) -> Component {
        let body = match &function.body {
            ArrowFunctionBody::FunctionBody(body) => return_expression(body),
            _ => function.get_expression(),
        };
        self.component(&function.params, body)
    }

    fn component(
        &mut self,
        params: &FormalParameters<'_>,
        body: Option<&Expression<'_>>,
    ) -> Component {
        let (parameter, known_parameter) = self.parameter(params);
        let mut sites = Vec::new();
        let mut complete = body.is_some_and(|body| self.render_expression(body, &mut sites));
        if let Some(parameter) = &parameter {
            for site in &sites {
                for attribute in &site.attrs {
                    if let Attribute::Spread { offset, .. } = attribute {
                        self.facts
                            .forwarding_spreads
                            .insert(*offset, parameter.binding);
                    }
                }
            }
            complete = complete && self.spread_only_binding(parameter.binding, true);
        }
        Component {
            parameter,
            sites,
            complete: complete && known_parameter,
        }
    }

    fn parameter(&self, params: &FormalParameters<'_>) -> (Option<Parameter>, bool) {
        let Some(first) = params.items.first() else {
            return (None, params.rest.is_none());
        };
        let (binding, omitted) = match &first.pattern {
            BindingPattern::BindingIdentifier(id) => (id.symbol_id.get(), Vec::new()),
            BindingPattern::ObjectPattern(pattern) => {
                let Some(rest) = &pattern.rest else {
                    return (None, false);
                };
                let BindingPattern::BindingIdentifier(id) = &rest.argument else {
                    return (None, false);
                };
                let Some(omitted) = pattern
                    .properties
                    .iter()
                    .map(|prop| {
                        prop.key
                            .static_name()
                            .and_then(|key| key.as_str().map(str::to_owned))
                    })
                    .collect::<Option<Vec<_>>>()
                else {
                    return (None, false);
                };
                (id.symbol_id.get(), omitted)
            }
            _ => return (None, false),
        };
        let param = binding
            .filter(|binding| self.spread_only_binding(*binding, false))
            .map(|binding| Parameter { binding, omitted });
        let known = param.is_some();
        (param, known)
    }

    fn render_expression(&self, expr: &Expression<'_>, sites: &mut Vec<Site>) -> bool {
        match expr.get_inner_expression() {
            Expression::JSXElement(element) => self.render_element(element, sites),
            Expression::JSXFragment(fragment) => self.render_children(&fragment.children, sites),
            Expression::ConditionalExpression(expr) => {
                self.render_expression(&expr.consequent, sites)
                    & self.render_expression(&expr.alternate, sites)
            }
            Expression::NullLiteral(_)
            | Expression::BooleanLiteral(_)
            | Expression::StringLiteral(_)
            | Expression::NumericLiteral(_) => true,
            _ => false,
        }
    }

    fn render_element(&self, element: &JSXElement<'_>, sites: &mut Vec<Site>) -> bool {
        let site = self.site(&element.opening_element);
        let children_visible = matches!(site.tag, Tag::Intrinsic(_));
        sites.push(site);
        if children_visible {
            self.render_children(&element.children, sites)
        } else {
            element
                .children
                .iter()
                .all(|child| matches!(child, JSXChild::Text(_)))
        }
    }

    fn render_children(&self, children: &[JSXChild<'_>], sites: &mut Vec<Site>) -> bool {
        let mut complete = true;
        for child in children {
            complete &= match child {
                JSXChild::Element(element) => self.render_element(element, sites),
                JSXChild::Fragment(fragment) => self.render_children(&fragment.children, sites),
                JSXChild::ExpressionContainer(container) => container
                    .expression
                    .as_expression()
                    .is_none_or(|expr| self.render_expression(expr, sites)),
                JSXChild::Text(_) => true,
                JSXChild::Spread(_) => false,
            };
        }
        complete
    }
}

pub(super) fn return_expression<'a, 'b>(body: &'b FunctionBody<'a>) -> Option<&'b Expression<'a>> {
    let [Statement::ReturnStatement(statement)] = body.statements.as_slice() else {
        return None;
    };
    statement.argument.as_ref()
}

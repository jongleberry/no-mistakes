use super::{
    ArrowFunctionBody, ArrowFunctionExpression, Attribute, BindingPattern, Collector, Component,
    Expression, FormalParameters, Function, FunctionBody, JSXChild, JSXElement, Parameter, Site,
    Statement, Tag,
};

impl Collector<'_, '_> {
    pub(super) fn function_component(&mut self, function: &Function<'_>) -> Component {
        let body = function.body.as_ref();
        self.component(
            &function.params,
            body.is_some(),
            body.and_then(|body| final_return(body)),
            body.is_some_and(|body| return_expression(body).is_some()),
        )
    }

    pub(super) fn arrow_component(&mut self, function: &ArrowFunctionExpression<'_>) -> Component {
        let (body, direct) = match &function.body {
            ArrowFunctionBody::FunctionBody(body) => {
                (final_return(body), return_expression(body).is_some())
            }
            _ => (function.get_expression(), true),
        };
        self.component(&function.params, true, body, direct)
    }

    fn component(
        &mut self,
        params: &FormalParameters<'_>,
        implemented: bool,
        body: Option<&Expression<'_>>,
        direct: bool,
    ) -> Component {
        let (mut parameter, simple) = self.parameter(params);
        // Setup code can mutate the props object without naming the parameter.
        if !(direct && simple) && self.indirect_access() {
            parameter = None;
        }
        let mut sites = Vec::new();
        let mut complete = body.is_some_and(|body| self.render_expression(body, &mut sites));
        if let Some(parameter) = parameter.as_ref().filter(|_| direct && simple) {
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
            selected_keys: implemented
                .then(|| self.selected_keys(params, parameter.as_ref(), &sites))
                .flatten(),
            parameter,
            sites,
            complete: direct && complete && simple,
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
        let simple = binding.is_some_and(|binding| self.spread_only_binding(binding, false));
        let param = binding
            .filter(|binding| simple || self.stable_object(*binding))
            .map(|binding| Parameter { binding, omitted });
        (param, simple)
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

pub(super) fn final_return<'a, 'b>(body: &'b FunctionBody<'a>) -> Option<&'b Expression<'a>> {
    let (Statement::ReturnStatement(ret), setup) = body.statements.split_last()? else {
        return None;
    };
    setup
        .iter()
        .all(|statement| {
            matches!(statement, Statement::VariableDeclaration(decl) if decl.kind.is_const())
                || matches!(statement, Statement::FunctionDeclaration(_))
        })
        .then_some(ret.argument.as_ref()?)
}

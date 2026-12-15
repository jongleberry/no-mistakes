use oxc_ast::ast::{
    Argument, BindingPattern, CallExpression, ChainElement, Expression, IdentifierReference,
    ObjectPattern,
};
use oxc_semantic::Semantic;
use oxc_span::Span;
use oxc_syntax::symbol::SymbolId;
use std::collections::HashMap;

mod bindings;
mod constants;
use bindings::{
    apply_member, apply_step, chain_step, is_module_object_global, is_node_module_call_arg,
    symbol_source, Step, SymbolSource,
};
pub(super) use bindings::{is_node_module_specifier, member_parts};
pub(super) use constants::{inner_loader_span, static_property_name};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum LoaderOrigin {
    ModuleObject,
    ModuleNamespace,
    Factory,
    Loader,
}

#[derive(Default)]
pub(super) struct LoaderResolver {
    bindings: HashMap<SymbolId, Option<LoaderOrigin>>,
}

impl LoaderResolver {
    pub(super) fn origin<'a>(
        &mut self,
        semantic: &Semantic<'a>,
        mut expression: &Expression<'a>,
    ) -> Option<LoaderOrigin> {
        let mut steps = Vec::new();
        let mut origin = loop {
            match self.step_expression(semantic, expression, &mut steps) {
                Ok(next) => expression = next,
                Err(resolved) => break resolved,
            }
        };
        for step in steps.into_iter().rev() {
            origin = apply_step(&mut self.bindings, origin, step);
        }
        origin
    }

    fn step_expression<'e, 'a: 'e>(
        &mut self,
        semantic: &Semantic<'a>,
        expression: &'e Expression<'a>,
        steps: &mut Vec<Step<'a>>,
    ) -> Result<&'e Expression<'a>, Option<LoaderOrigin>> {
        match expression.get_inner_expression() {
            Expression::Identifier(id) => self.step_identifier(semantic, id, steps),
            Expression::CallExpression(call) => {
                steps.push(Step::Call(is_node_module_call_arg(call)));
                Ok(&call.callee)
            }
            Expression::ChainExpression(chain) => {
                let (step, next) = chain_step(semantic, chain).ok_or(None)?;
                steps.push(step);
                Ok(next)
            }
            other => {
                let (object, property) = member_parts(semantic, other).ok_or(None)?;
                steps.push(Step::Member(property));
                Ok(object)
            }
        }
    }

    fn step_identifier<'e, 'a: 'e>(
        &mut self,
        semantic: &Semantic<'a>,
        id: &IdentifierReference<'a>,
        steps: &mut Vec<Step<'a>>,
    ) -> Result<&'e Expression<'a>, Option<LoaderOrigin>> {
        if id.name == "require" {
            return Err(Some(LoaderOrigin::Loader));
        }
        let reference = semantic.scoping().get_reference(id.reference_id());
        let Some(symbol) = reference.symbol_id() else {
            return Err(
                is_module_object_global(id.name.as_str()).then_some(LoaderOrigin::ModuleObject)
            );
        };
        if let Some(cached) = self.bindings.get(&symbol) {
            return Err(*cached);
        }
        self.bindings.insert(symbol, None);
        steps.push(Step::Cache(symbol));
        match symbol_source(semantic, symbol) {
            Some(SymbolSource::Known(known)) => Err(Some(known)),
            Some(SymbolSource::Alias(value, member)) => {
                if member {
                    steps.push(Step::Member("createRequire".into()));
                }
                Ok(value)
            }
            None => Err(None),
        }
    }

    pub(super) fn identifier_origin<'a>(
        &mut self,
        semantic: &Semantic<'a>,
        id: &IdentifierReference<'a>,
    ) -> Option<LoaderOrigin> {
        if id.name == "require" {
            return Some(LoaderOrigin::Loader);
        }
        let symbol = semantic
            .scoping()
            .get_reference(id.reference_id())
            .symbol_id()?;
        self.symbol_origin(semantic, symbol)
    }

    pub(super) fn symbol_origin<'a>(
        &mut self,
        semantic: &Semantic<'a>,
        symbol: SymbolId,
    ) -> Option<LoaderOrigin> {
        if let Some(cached) = self.bindings.get(&symbol) {
            return *cached;
        }
        self.bindings.insert(symbol, None);
        let origin = match symbol_source(semantic, symbol) {
            Some(SymbolSource::Known(known)) => Some(known),
            Some(SymbolSource::Alias(value, member)) => {
                let base = self.origin(semantic, value);
                if member {
                    apply_member(base, "createRequire")
                } else {
                    base
                }
            }
            None => None,
        };
        self.bindings.insert(symbol, origin);
        origin
    }

    pub(super) fn member_origin<'a>(
        &mut self,
        semantic: &Semantic<'a>,
        object: &Expression<'a>,
        property: &str,
    ) -> Option<LoaderOrigin> {
        apply_member(self.origin(semantic, object), property)
    }
}

pub(super) fn module_path(expression: &Expression<'_>) -> Option<String> {
    no_mistakes_ts_facts::extract::static_import_specifier(expression)
}

pub(super) fn first_arg_module_path(call: &CallExpression<'_>) -> Option<String> {
    call.arguments
        .first()
        .and_then(Argument::as_expression)
        .and_then(module_path)
}

pub(super) fn inner_call_span(expression: &Expression<'_>) -> Option<Span> {
    match expression.get_inner_expression() {
        Expression::CallExpression(call) => Some(call.span),
        Expression::ChainExpression(chain) => match &chain.expression {
            ChainElement::CallExpression(call) => Some(call.span),
            _ => None,
        },
        _ => None,
    }
}

pub(super) fn object_pattern_escapes_node_module(pattern: &ObjectPattern<'_>) -> bool {
    pattern.rest.is_some()
        || pattern.properties.iter().any(|property| {
            let name = (!property.key.is_computed())
                .then(|| no_mistakes_ts_facts::ast::property_key_name(&property.key))
                .flatten();
            name.is_none()
                || (name.as_deref() == Some("createRequire")
                    && !matches!(property.value, BindingPattern::BindingIdentifier(_)))
        })
}

use super::visitors;
use super::{shared, CallArgs};
use oxc_ast::ast::{
    BindingPattern, Expression, FormalParameters, FunctionBody, Statement, VariableDeclarationKind,
};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

#[derive(Clone)]
pub(super) enum LocalValue<'a> {
    Here(&'a Expression<'a>),
    Bound(&'a Expression<'a>, Option<Rc<Frame<'a>>>),
    Literal(String),
}

pub(super) struct Frame<'a> {
    pub(super) parent: Option<Rc<Frame<'a>>>,
    pub(super) locals: BTreeMap<&'a str, LocalValue<'a>>,
    pub(super) shadowed: BTreeSet<String>,
    pub(super) config_param: Option<&'a str>,
}

impl<'a> Frame<'a> {
    pub(super) fn child(parent: Option<Rc<Self>>, config_param: Option<&'a str>) -> Self {
        Self {
            parent,
            locals: BTreeMap::new(),
            shadowed: BTreeSet::new(),
            config_param,
        }
    }

    pub(super) fn shadow_params(&mut self, params: &'a FormalParameters<'a>) {
        for param in &params.items {
            self.shadow_pattern(&param.pattern);
        }
        if let Some(rest) = &params.rest {
            self.shadow_pattern(&rest.rest.argument);
        }
    }

    pub(super) fn bind_args(
        &mut self,
        params: &'a FormalParameters<'a>,
        args: CallArgs<'a, '_, '_>,
        reassigned: &BTreeSet<String>,
    ) {
        match args {
            CallArgs::SameFile(call, caller) => {
                for (param, arg) in params.items.iter().zip(&call.arguments) {
                    let Some(expr) = arg.as_expression() else {
                        break;
                    };
                    if let BindingPattern::BindingIdentifier(id) = &param.pattern {
                        if !reassigned.contains(id.name.as_str()) {
                            self.locals.insert(
                                id.name.as_str(),
                                LocalValue::Bound(expr, caller.frame.clone()),
                            );
                        }
                    }
                }
            }
            CallArgs::Literals(lits) => {
                for (param, lit) in params.items.iter().zip(lits) {
                    if let (BindingPattern::BindingIdentifier(id), Some(value)) =
                        (&param.pattern, lit)
                    {
                        if !reassigned.contains(id.name.as_str()) {
                            self.locals
                                .insert(id.name.as_str(), LocalValue::Literal(value.clone()));
                        }
                    }
                }
            }
        }
    }

    pub(super) fn extend_from_body(&mut self, body: &'a FunctionBody<'a>) {
        for stmt in &body.statements {
            match stmt {
                Statement::VariableDeclaration(decl) => {
                    for declarator in &decl.declarations {
                        self.shadow_pattern(&declarator.id);
                        if decl.kind == VariableDeclarationKind::Const {
                            if let (BindingPattern::BindingIdentifier(id), Some(init)) =
                                (&declarator.id, declarator.init.as_ref())
                            {
                                self.locals.insert(id.name.as_str(), LocalValue::Here(init));
                            }
                        }
                    }
                }
                Statement::FunctionDeclaration(func) => {
                    if let Some(id) = &func.id {
                        self.locals.remove(id.name.as_str());
                        self.shadowed.insert(id.name.to_string());
                    }
                }
                _ => {}
            }
        }
        for name in visitors::hoisted_vars(body) {
            self.locals.remove(name.as_str());
            self.shadowed.insert(name);
        }
    }

    fn shadow_pattern(&mut self, pattern: &BindingPattern<'_>) {
        for name in shared::binding_pattern_names(pattern) {
            self.locals.remove(name.as_str());
            self.shadowed.insert(name);
        }
    }
}

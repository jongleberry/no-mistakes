use super::{shared, Ctx};
use oxc_ast::ast::{CallExpression, Expression, FormalParameters, FunctionBody};
use std::rc::Rc;

mod frame;
mod lookup;
mod property;
mod visitors;

use frame::{Frame, LocalValue};

#[derive(Clone)]
pub(super) struct Scope<'a, 'b, 'c> {
    pub(super) ctx: &'b Ctx<'a, 'c>,
    frame: Option<Rc<Frame<'a>>>,
}

pub(super) enum Resolved<'a, 'b, 'c> {
    Expr(&'a Expression<'a>, Scope<'a, 'b, 'c>),
    Literal(String),
}

pub(super) enum CallArgs<'a, 'b, 'c> {
    SameFile(&'a CallExpression<'a>, &'b Scope<'a, 'b, 'c>),
    Literals(&'b [Option<String>]),
}

impl<'a, 'b, 'c> Scope<'a, 'b, 'c> {
    pub(super) fn top(ctx: &'b Ctx<'a, 'c>) -> Self {
        Self { ctx, frame: None }
    }

    pub(super) fn from_params(
        ctx: &'b Ctx<'a, 'c>,
        params: &'a FormalParameters<'a>,
        config_param: Option<&'a str>,
    ) -> Self {
        let mut frame = Frame::child(None, config_param);
        frame.shadow_params(params);
        Self {
            ctx,
            frame: Some(Rc::new(frame)),
        }
    }

    pub(super) fn from_body(
        ctx: &'b Ctx<'a, 'c>,
        body: &'a FunctionBody<'a>,
        params: &'a FormalParameters<'a>,
        fn_name: Option<&'a str>,
        config_param: Option<&'a str>,
    ) -> Self {
        let mut frame = Frame::child(None, config_param);
        frame.shadow_params(params);
        if let Some(name) = fn_name {
            frame.shadowed.insert(name.to_owned());
        }
        frame.extend_from_body(body);
        Self {
            ctx,
            frame: Some(Rc::new(frame)),
        }
    }

    pub(super) fn child_from_params(&self, params: &'a FormalParameters<'a>) -> Self {
        let mut frame = Frame::child(self.frame.clone(), None);
        frame.shadow_params(params);
        Self {
            ctx: self.ctx,
            frame: Some(Rc::new(frame)),
        }
    }

    pub(super) fn child_with_literal(
        &self,
        params: &'a FormalParameters<'a>,
        param: &'a str,
        value: String,
    ) -> Self {
        let mut frame = Frame::child(self.frame.clone(), None);
        frame.shadow_params(params);
        frame.locals.insert(param, LocalValue::Literal(value));
        Self {
            ctx: self.ctx,
            frame: Some(Rc::new(frame)),
        }
    }

    pub(super) fn child_from_expr_call(
        &self,
        params: &'a FormalParameters<'a>,
        args: CallArgs<'a, '_, '_>,
    ) -> Self {
        let mut frame = Frame::child(self.frame.clone(), None);
        frame.shadow_params(params);
        frame.bind_args(params, args, &self.ctx.reassigned);
        Self {
            ctx: self.ctx,
            frame: Some(Rc::new(frame)),
        }
    }

    pub(super) fn child_from_call(
        &self,
        body: &'a FunctionBody<'a>,
        params: &'a FormalParameters<'a>,
        fn_name: Option<&'a str>,
        args: CallArgs<'a, '_, '_>,
    ) -> Self {
        let mut frame = Frame::child(self.frame.clone(), None);
        frame.shadow_params(params);
        if let Some(name) = fn_name {
            frame.shadowed.insert(name.to_owned());
        }
        frame.bind_args(params, args, &self.ctx.reassigned);
        frame.extend_from_body(body);
        Self {
            ctx: self.ctx,
            frame: Some(Rc::new(frame)),
        }
    }
}

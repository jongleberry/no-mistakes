use oxc_ast::ast::{
    Argument, BindingIdentifier, BindingPattern, CallExpression, Declaration,
    ExportDefaultDeclarationKind, Expression, FormalParameters, Program, Statement,
    VariableDeclaration,
};
use oxc_span::{GetSpan, Span};
use std::collections::HashMap;

pub(super) fn declarations(program: &Program<'_>) -> HashMap<String, Helper> {
    let mut helpers = HashMap::new();
    let mut add = |id: &BindingIdentifier<'_>, span: Helper| {
        helpers.insert(id.name.to_string(), span);
    };
    for stmt in &program.body {
        match stmt {
            Statement::FunctionDeclaration(f) if !f.generator => {
                if let (Some(id), Some(body)) = (&f.id, &f.body) {
                    add(id, Helper::new(body.span, &f.params));
                }
            }
            Statement::VariableDeclaration(v) => variables(v, &mut add),
            Statement::ExportDeclaration(e) => match &e.declaration {
                Declaration::FunctionDeclaration(f) if !f.generator => {
                    if let (Some(id), Some(body)) = (&f.id, &f.body) {
                        add(id, Helper::new(body.span, &f.params));
                    }
                }
                Declaration::VariableDeclaration(v) => variables(v, &mut add),
                _ => {}
            },
            Statement::ExportDefaultDeclaration(e) => {
                if let ExportDefaultDeclarationKind::FunctionDeclaration(f) = &e.declaration {
                    if !f.generator {
                        if let (Some(id), Some(body)) = (&f.id, &f.body) {
                            add(id, Helper::new(body.span, &f.params));
                        }
                    }
                }
            }
            _ => {}
        }
    }
    helpers
}

fn variables(v: &VariableDeclaration<'_>, add: &mut impl FnMut(&BindingIdentifier<'_>, Helper)) {
    for decl in &v.declarations {
        if let (BindingPattern::BindingIdentifier(id), Some(init)) = (&decl.id, &decl.init) {
            match init.get_inner_expression() {
                Expression::ArrowFunctionExpression(f) => {
                    add(id, Helper::new(f.body.span(), &f.params));
                }
                Expression::FunctionExpression(f) if !f.generator => {
                    if let Some(body) = &f.body {
                        add(id, Helper::new(body.span, &f.params));
                    }
                }
                _ => {}
            }
        }
    }
}

pub(super) struct Helper {
    body: Span,
    defaults: Vec<(usize, Span)>,
    patterns: Vec<Span>,
}

impl Helper {
    fn new(body: Span, params: &FormalParameters<'_>) -> Self {
        let mut defaults = Vec::new();
        let mut patterns = Vec::new();
        for (index, param) in params.items.iter().enumerate() {
            if let Some(init) = &param.initializer {
                defaults.push((index, init.span()));
            }
            if !matches!(param.pattern, BindingPattern::BindingIdentifier(_)) {
                patterns.push(param.pattern.span());
            }
        }
        Self {
            body,
            defaults,
            patterns,
        }
    }

    pub(super) fn apply(
        &self,
        call: &CallExpression<'_>,
        mutable: bool,
        hits: &mut super::super::FileTraitHits,
        index: usize,
    ) {
        let known = &mut hits.helpers[index];
        let uncertain = &mut hits.uncertain[index];
        uncertain.extend(&self.patterns);
        if mutable {
            uncertain.push(self.body);
        } else {
            known.push(self.body);
        }
        for &(position, span) in &self.defaults {
            if call
                .arguments
                .iter()
                .take(position + 1)
                .any(|arg| matches!(arg, Argument::SpreadElement(_)))
            {
                uncertain.push(span);
                continue;
            }
            match call.arguments.get(position) {
                None if !mutable => known.push(span),
                Some(arg)
                    if arg
                        .as_expression()
                        .is_some_and(|expr| expr.get_inner_expression().is_literal()) => {}
                _ => uncertain.push(span),
            }
        }
    }
}

use super::resolve::FileResolveCtx;
use super::resolve_helpers::RepoDeclLookup;
use super::types::{
    Argument, ArgumentValue, CSharpCallKind, CSharpCallableDecl, CSharpInvocation, Parameter,
};
use std::path::Path;

pub(super) type Candidate<'a> = (&'a Path, &'a CSharpCallableDecl);

impl FileResolveCtx<'_> {
    pub(super) fn argument_type<'a>(
        &'a self,
        inv: &CSharpInvocation,
        arg: &Argument,
    ) -> Option<&'a str> {
        match &arg.value {
            ArgumentValue::Exact(ty) => Some(ty),
            ArgumentValue::Binding(name) => self.binding_type(inv, name),
            ArgumentValue::Unknown => None,
        }
    }

    // An exact built-in identity conversion beats implicit conversions. Never
    // rank user conversions or compare unqualified user type spellings.
    fn exact_arguments(&self, inv: &CSharpInvocation, decl: &CSharpCallableDecl) -> bool {
        if inv.arguments.len() != decl.parameters.len() {
            return false;
        }
        inv.arguments.iter().enumerate().all(|(index, arg)| {
            let Some(ty) = self.argument_type(inv, arg) else {
                return false;
            };
            exact_argument(decl, index, arg, ty)
        })
    }

    pub(super) fn lookup_repo_decl(&self, fq: &str, inv: &CSharpInvocation) -> RepoDeclLookup {
        let Some(entries) = self.decls_by_fq.get(fq) else {
            return RepoDeclLookup::NotFound;
        };
        let mut visible = Vec::new();
        for &(path, decl) in entries {
            if !self.is_visible(path, fq)
                || (inv.type_arity != 0 && inv.type_arity != decl.type_arity)
                || !arguments_compatible(inv, decl)
            {
                continue;
            }
            match self.accessible(path, decl, inv) {
                Some(true) => visible.push((path, decl)),
                Some(false) => {}
                None => return RepoDeclLookup::Unknown("member accessibility is uncertain"),
            }
        }
        let (path, decl) = match visible.as_slice() {
            [] => return RepoDeclLookup::NotFound,
            [only] => *only,
            candidates if candidates.iter().any(|(_, decl)| decl.constrained) => {
                return RepoDeclLookup::Unknown(
                    "overload applicability depends on generic constraints",
                );
            }
            _ => {
                let mut exact = visible.into_iter().filter(|(_, d)| {
                    d.type_arity == inv.type_arity && self.exact_arguments(inv, d)
                });
                let Some(best) = exact.next() else {
                    return RepoDeclLookup::Unknown("no unique overload with exact argument types");
                };
                if exact.next().is_some() {
                    return RepoDeclLookup::Unknown("no unique overload with exact argument types");
                }
                best
            }
        };
        if decl.conditional {
            return RepoDeclLookup::Unknown("declaration depends on build symbols");
        }
        if decl.runtime_dispatch && !matches!(inv.kind, CSharpCallKind::Base { .. }) {
            return RepoDeclLookup::Unknown(
                "interface or virtual dispatch depends on the runtime receiver",
            );
        }
        RepoDeclLookup::Found(self.repo_target(path, &decl.canonical_scope))
    }
}

fn arguments_compatible(inv: &CSharpInvocation, decl: &CSharpCallableDecl) -> bool {
    inv.arguments.iter().enumerate().all(|(i, arg)| {
        let Some(param) = parameter_for(decl, i, arg) else {
            // Extra positional arguments may be elements of a params array.
            return arg.name.is_none();
        };
        if arg.name.is_some()
            && inv.arguments[..i]
                .iter()
                .enumerate()
                .any(|(previous, other)| parameter_for(decl, previous, other) == Some(param))
        {
            return false;
        }
        arg.mode == param.mode || (arg.mode.is_none() && param.mode == Some("in"))
    })
}

fn parameter_for<'a>(
    decl: &'a CSharpCallableDecl,
    index: usize,
    arg: &Argument,
) -> Option<&'a Parameter> {
    match &arg.name {
        Some(name) => decl.parameters.iter().find(|p| &p.name == name),
        None => decl.parameters.get(index),
    }
}

pub(super) fn exact_argument(
    decl: &CSharpCallableDecl,
    index: usize,
    arg: &Argument,
    ty: &str,
) -> bool {
    matches!(ty.trim_end_matches('?'), "int" | "string" | "bool" | "char")
        && parameter_for(decl, index, arg).is_some_and(|p| p.ty == ty && p.mode == arg.mode)
}

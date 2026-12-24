use super::super::imports::ImportBinding;
use super::{parts, Ctx};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Argument, Expression, ImportDeclarationSpecifier, Program, Statement, StaticMemberExpression,
};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Role {
    Define,
    Merge,
}

/// The public config helper a callee names, and whether the program imports it
/// directly, which the declared deadlines need as proof.
pub(super) fn role(
    callee: &Expression<'_>,
    program: Option<&Program<'_>>,
    ctx: &Ctx<'_, '_>,
) -> Option<(Role, bool)> {
    let callee = unwrap_ts_wrappers(callee);
    let (local, function) = match callee {
        Expression::Identifier(identifier) => (identifier.name.as_str(), None),
        Expression::StaticMemberExpression(member) => match &member.object {
            Expression::Identifier(object) => {
                (object.name.as_str(), Some(member.property.name.as_str()))
            }
            _ => return None,
        },
        _ => return None,
    };
    let required = ctx
        .bindings
        .get(local)
        .and_then(|bound| ctx.module_require_import(local, bound));
    let declared = ctx.bindings.contains_key(local) || ctx.functions.contains_key(local);
    if declared && required.is_none() {
        return None;
    }
    let import = required.as_ref().or_else(|| ctx.imports.get(local));
    if let Some(import) = import {
        let exported = match function {
            None => import.imported.as_str(),
            Some(function) if import.imported == "*" || required.is_some() => function,
            Some(_) => "",
        };
        let role = match (import.source.as_str(), exported) {
            ("vitest/config" | "vite", "mergeConfig") => Some(Role::Merge),
            ("vitest/config" | "vite", "defineConfig") | ("vitest/config", "defineProject") => {
                Some(Role::Define)
            }
            _ => None,
        };
        if let Some(role) = role {
            let direct = program.is_some_and(|program| is_direct_esm_import(program, local));
            return Some((role, direct));
        }
    }
    // A package can re-export Vite's `mergeConfig`.
    (function.unwrap_or(local) == "mergeConfig").then_some((Role::Merge, false))
}

/// Whether this entry of `projects` is the result of a function of the repository.
pub(super) fn wraps_config(entry: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    matches!(unwrap_ts_wrappers(entry), Expression::CallExpression(call)
        if role(&call.callee, None, ctx).is_none() && runs_repository_code(&call.callee, ctx))
}

/// Whether the callee is a function of the repository and not of a package. It can
/// join its argument with a shared config that the call does not show.
pub(super) fn runs_repository_code(callee: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    let mut owner = unwrap_ts_wrappers(callee);
    loop {
        owner = unwrap_ts_wrappers(match owner {
            Expression::StaticMemberExpression(member) => &member.object,
            Expression::CallExpression(call) => &call.callee,
            _ => break,
        });
    }
    let Expression::Identifier(identifier) = owner else {
        return true;
    };
    let name = identifier.name.as_str();
    let bound = ctx.bindings.get(name).copied();
    let required = bound.and_then(|bound| ctx.module_require_import(name, bound));
    if required.is_none() && (bound.is_some() || ctx.functions.contains_key(name)) {
        return true;
    }
    required
        .or_else(|| ctx.imports.get(name).cloned())
        .and_then(|import| ctx.resolver.resolve(&import.source, ctx.path))
        .is_some_and(|path| !path.iter().any(|folder| folder == "node_modules"))
}

pub(super) fn is_public_merge(arguments: &[Argument<'_>]) -> bool {
    arguments.len() == 2
        || (arguments.len() == 3 && arguments[2].as_expression().is_some_and(parts::is_boolean))
}

/// `shared.base` for `import * as shared`.
pub(super) fn namespace_import(
    member: &StaticMemberExpression<'_>,
    imports: &BTreeMap<String, ImportBinding>,
) -> Option<ImportBinding> {
    let Expression::Identifier(object) = &member.object else {
        return None;
    };
    let import = imports.get(object.name.as_str())?;
    (import.imported == "*").then(|| ImportBinding {
        source: import.source.clone(),
        imported: member.property.name.to_string(),
    })
}

fn is_direct_esm_import(program: &Program<'_>, name: &str) -> bool {
    program.body.iter().any(|statement| {
        let Statement::ImportDeclaration(import) = statement else {
            return false;
        };
        !import.import_kind.is_type()
            && import
                .specifiers
                .iter()
                .flatten()
                .any(|specifier| match specifier {
                    ImportDeclarationSpecifier::ImportSpecifier(specifier) => {
                        !specifier.import_kind.is_type() && specifier.local.name == name
                    }
                    ImportDeclarationSpecifier::ImportNamespaceSpecifier(specifier) => {
                        specifier.local.name == name
                    }
                    ImportDeclarationSpecifier::ImportDefaultSpecifier(_) => false,
                })
    })
}

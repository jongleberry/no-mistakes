//! In `{ query: Run } & (A | B)`, the inline property survives only if
//! neither arm can redeclare it. Never pool properties from different arms.
use super::{ScopeCollector, Span, TSSignature, TSType, TSTypeName};
use no_mistakes_ts_facts::ast::property_key_name;
use oxc_ast::ast::{BindingIdentifier, Declaration, Program, Statement};

pub(in super::super) struct PendingProperty {
    executor: String,
    alias: Option<String>,
    key: String,
    local: String,
    start: u32,
    scope: Span,
}

fn reference(ty: &TSType<'_>) -> Option<String> {
    let TSType::TSTypeReference(reference) = ty else {
        return None;
    };
    let TSTypeName::IdentifierReference(id) = &reference.type_name else {
        return None;
    };
    reference
        .type_arguments
        .is_none()
        .then(|| id.name.to_string())
}

fn disjoint_union(ty: &TSType<'_>, key: &str) -> bool {
    let TSType::TSUnionType(union) = ty else {
        return false;
    };
    union.types.iter().all(|arm| {
        let TSType::TSTypeLiteral(object) = arm else {
            return false;
        };
        object.members.iter().all(|member| {
            matches!(member, TSSignature::TSPropertySignature(field)
                if !field.key.is_computed() && property_key_name(&field.key).is_some_and(|name| name != key))
        })
    })
}

// The configured type must be the whole annotation of one required field.
fn executor(members: &[&TSSignature<'_>], key: &str) -> Option<String> {
    let mut name = None;
    for member in members {
        let TSSignature::TSPropertySignature(field) = member else {
            return None;
        };
        if field.key.is_computed() {
            return None;
        }
        if property_key_name(&field.key)? == key {
            if name.is_some() || field.optional {
                return None;
            }
            name = Some(reference(&field.type_annotation.as_ref()?.type_annotation)?);
        }
    }
    name
}

impl ScopeCollector {
    pub(super) fn check_siblings(
        &mut self,
        members: &[&TSSignature<'_>],
        siblings: &[&TSType<'_>],
        key: &str,
        local: &BindingIdentifier<'_>,
        scope: Span,
    ) {
        let start = local.span.start;
        self.found.opaque_parameters.insert(start);
        let Some(executor) = executor(members, key) else {
            return;
        };
        let alias = match siblings {
            [ty] if disjoint_union(ty, key) => None,
            [ty] => match reference(ty) {
                Some(name) => Some(name),
                None => return,
            },
            _ => return,
        };
        self.pending_properties.push(PendingProperty {
            alias,
            executor,
            key: key.to_string(),
            local: local.name.to_string(),
            start,
            scope,
        });
    }

    // An alias may be declared later, or shadowed anywhere in the local scope.
    pub(in super::super) fn finish_properties(&mut self, program: &Program<'_>) {
        if self.pending_properties.is_empty() {
            return;
        }
        let mut aliases = std::collections::HashMap::new();
        for statement in &program.body {
            let declaration = match statement {
                Statement::ExportDeclaration(export) => Some(&export.declaration),
                _ => statement.as_declaration(),
            };
            if let Some(Declaration::TSTypeAliasDeclaration(alias)) = declaration {
                let ty = alias
                    .type_parameters
                    .is_none()
                    .then_some(&alias.type_annotation);
                aliases
                    .entry(alias.id.name.as_str())
                    .and_modify(|old| *old = None)
                    .or_insert(ty);
            }
        }
        for item in self.pending_properties.drain(..) {
            let shadowed = self.type_shadows.iter().any(|(name, span)| {
                (name == &item.executor || Some(name) == item.alias.as_ref())
                    && span.start <= item.start
                    && item.start < span.end
            });
            let disjoint = item.alias.as_ref().is_none_or(|name| {
                aliases
                    .get(name.as_str())
                    .is_some_and(|ty| ty.is_some_and(|ty| disjoint_union(ty, &item.key)))
            });
            if !shadowed && disjoint {
                self.found.opaque_parameters.remove(&item.start);
                self.found.add(&item.local, item.scope);
            }
        }
    }
}

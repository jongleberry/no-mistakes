use super::unwrap_keep_non_null;
use crate::ts::imports::{is_client_symbol, TsDynamoImports};
use oxc_ast::ast::{
    Declaration, Expression, Program, Statement, TSTupleElement, TSType, TSTypeName,
    TSTypeOperatorOperator, TSTypeQueryExprName, TSTypeReference,
};
use rustc_hash::{FxHashMap, FxHashSet};

const MAX_TYPE_DEPTH: usize = 8;

#[derive(Clone, Debug, Default)]
pub(super) struct TypeHint {
    pub(super) definite: bool,
    pub(super) typeof_bindings: Vec<u32>,
}

impl TypeHint {
    pub(super) fn definite() -> Self {
        Self {
            definite: true,
            typeof_bindings: Vec::new(),
        }
    }

    pub(super) fn from_binding(bid: u32) -> Self {
        Self {
            definite: false,
            typeof_bindings: vec![bid],
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        !self.definite && self.typeof_bindings.is_empty()
    }

    pub(super) fn merge(&mut self, other: Self) {
        self.definite |= other.definite;
        for bid in other.typeof_bindings {
            if !self.typeof_bindings.contains(&bid) {
                self.typeof_bindings.push(bid);
            }
        }
    }
}

pub(super) struct TypeIndex<'a> {
    top_aliases: FxHashMap<&'a str, &'a TSType<'a>>,
    imports: &'a TsDynamoImports,
    bindings: &'a FxHashMap<u32, u32>,
    shadows: Vec<FxHashSet<String>>,
}

impl<'a> TypeIndex<'a> {
    pub(super) fn new(
        program: &'a Program<'a>,
        imports: &'a TsDynamoImports,
        bindings: &'a FxHashMap<u32, u32>,
    ) -> Self {
        let mut top_aliases = FxHashMap::default();
        for stmt in &program.body {
            let decl = match stmt {
                Statement::TSTypeAliasDeclaration(t) => Some(t.as_ref()),
                Statement::ExportDeclaration(exp) => match &exp.declaration {
                    Declaration::TSTypeAliasDeclaration(t) => Some(t.as_ref()),
                    _ => None,
                },
                _ => None,
            };
            if let Some(t) = decl {
                top_aliases.insert(t.id.name.as_str(), &t.type_annotation);
            }
        }
        Self {
            top_aliases,
            imports,
            bindings,
            shadows: Vec::new(),
        }
    }

    pub(super) fn push_scope(&mut self) {
        self.shadows.push(FxHashSet::default());
    }

    pub(super) fn pop_scope(&mut self) {
        self.shadows.pop();
    }

    pub(super) fn add_shadow(&mut self, name: &str) {
        if let Some(scope) = self.shadows.last_mut() {
            scope.insert(name.to_owned());
        }
    }

    fn is_shadowed(&self, name: &str) -> bool {
        self.shadows.iter().any(|s| s.contains(name))
    }

    pub(super) fn is_client_hint(&self, ty: &TSType<'_>) -> TypeHint {
        self.client_hint_at(ty, 0)
    }

    pub(super) fn is_map_hint(&self, ty: &TSType<'_>) -> TypeHint {
        self.map_hint_at(ty, 0)
    }

    pub(super) fn is_entries_hint(&self, ty: &TSType<'_>) -> TypeHint {
        self.entries_hint_at(ty, 0)
    }

    pub(super) fn is_record_hint(&self, ty: &TSType<'_>) -> TypeHint {
        self.record_hint_at(ty, 0)
    }

    pub(super) fn is_client_array_hint(&self, ty: &TSType<'_>) -> TypeHint {
        self.client_array_hint_at(ty, 0)
    }

    pub(super) fn prop_client_hint(&self, ty: &TSType<'_>, prop: &str) -> TypeHint {
        self.prop_client_hint_at(ty, prop, 0)
    }

    pub(super) fn expr_cast_client_hint(&self, expr: &Expression<'_>) -> TypeHint {
        self.expr_cast_hint(expr, |ty| self.is_client_hint(ty))
    }

    pub(super) fn expr_cast_map_hint(&self, expr: &Expression<'_>) -> TypeHint {
        self.expr_cast_hint(expr, |ty| self.is_map_hint(ty))
    }

    pub(super) fn expr_cast_entries_hint(&self, expr: &Expression<'_>) -> TypeHint {
        self.expr_cast_hint(expr, |ty| self.is_entries_hint(ty))
    }

    pub(super) fn expr_cast_record_hint(&self, expr: &Expression<'_>) -> TypeHint {
        self.expr_cast_hint(expr, |ty| self.is_record_hint(ty))
    }

    fn expr_cast_hint(
        &self,
        mut expr: &Expression<'_>,
        check: impl Fn(&TSType<'_>) -> TypeHint,
    ) -> TypeHint {
        let mut out = TypeHint::default();
        for _ in 0..8 {
            match expr {
                Expression::ParenthesizedExpression(p) => expr = &p.expression,
                Expression::TSNonNullExpression(n) => expr = &n.expression,
                Expression::TSAsExpression(a) => {
                    out.merge(check(&a.type_annotation));
                    expr = &a.expression;
                }
                Expression::TSSatisfiesExpression(s) => {
                    out.merge(check(&s.type_annotation));
                    expr = &s.expression;
                }
                Expression::TSTypeAssertion(t) => {
                    out.merge(check(&t.type_annotation));
                    expr = &t.expression;
                }
                _ => break,
            }
        }
        let _ = unwrap_keep_non_null(expr);
        out
    }

    fn is_wrapper_utility(name: &str) -> bool {
        matches!(
            name,
            "Readonly" | "NonNullable" | "Required" | "Partial" | "Promise" | "Awaited"
        )
    }

    fn first_type_arg<'t>(r: &'t TSTypeReference<'t>) -> Option<&'t TSType<'t>> {
        r.type_arguments.as_ref()?.params.first()
    }
}

include!("types_hint.rs");
include!("types_hint_extra.rs");

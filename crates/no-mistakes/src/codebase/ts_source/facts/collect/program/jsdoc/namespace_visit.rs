//! AST visitor extracting JSDoc `@import` binding usages (including
//! template-literal type interpolations and indexed/qualified namespace reads).
use super::namespace::ImportedBinding;
use oxc_ast::ast::{
    TSIndexedAccessType, TSLiteral, TSType, TSTypeName, TSTypeQuery, TSTypeQueryExprName,
    TSTypeReference,
};
use oxc_ast_visit::{walk, Visit};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Default)]
pub(super) struct BindingUsage {
    pub(super) seen: bool,
    pub(super) whole: bool,
    pub(super) members: BTreeSet<String>,
}

pub(super) struct BindingRefVisitor<'b> {
    bindings: &'b [ImportedBinding],
    usages: &'b mut [BindingUsage],
}

impl<'b> BindingRefVisitor<'b> {
    pub(super) fn new(bindings: &'b [ImportedBinding], usages: &'b mut [BindingUsage]) -> Self {
        Self { bindings, usages }
    }

    fn record_ident(&mut self, ident: &str) {
        for (idx, binding) in self.bindings.iter().enumerate() {
            if binding.local == ident {
                self.usages[idx].seen = true;
                if binding.is_namespace {
                    self.usages[idx].whole = true;
                }
            }
        }
    }

    fn record_qualified(&mut self, root: &str, member: &str) {
        for (idx, binding) in self.bindings.iter().enumerate() {
            if binding.local == root {
                self.usages[idx].seen = true;
                if binding.is_namespace {
                    self.usages[idx].members.insert(member.to_owned());
                }
            }
        }
    }

    fn record_type_name(&mut self, name: &TSTypeName<'_>) {
        match name {
            TSTypeName::IdentifierReference(id) => self.record_ident(id.name.as_str()),
            TSTypeName::QualifiedName(qn) => {
                if let Some((root, member)) = qualified_root_and_member(qn) {
                    self.record_qualified(root, member);
                }
            }
            TSTypeName::ThisExpression(_) => {}
        }
    }
}

impl<'a> Visit<'a> for BindingRefVisitor<'_> {
    fn visit_ts_indexed_access_type(&mut self, idx: &TSIndexedAccessType<'a>) {
        if let TSType::TSTypeReference(tr) = &idx.object_type {
            if let TSTypeName::IdentifierReference(id) = &tr.type_name {
                let name = id.name.as_str();
                if self
                    .bindings
                    .iter()
                    .any(|b| b.is_namespace && b.local == name)
                {
                    if let TSType::TSLiteralType(lit) = &idx.index_type {
                        if let TSLiteral::StringLiteral(s) = &lit.literal {
                            let member = no_mistakes_ts_facts::ast::js_literal(s).into_owned();
                            for (bi, b) in self.bindings.iter().enumerate() {
                                if b.local == name {
                                    self.usages[bi].seen = true;
                                    if b.is_namespace {
                                        self.usages[bi].members.insert(member.clone());
                                    }
                                }
                            }
                            return;
                        }
                    }
                    self.record_ident(name);
                    self.visit_ts_type(&idx.index_type);
                    return;
                }
            }
        }
        walk::walk_ts_indexed_access_type(self, idx);
    }

    fn visit_ts_type_reference(&mut self, tr: &TSTypeReference<'a>) {
        self.record_type_name(&tr.type_name);
        if let Some(args) = &tr.type_arguments {
            self.visit_ts_type_parameter_instantiation(args);
        }
    }

    fn visit_ts_type_query(&mut self, tq: &TSTypeQuery<'a>) {
        match &tq.expr_name {
            TSTypeQueryExprName::IdentifierReference(id) => self.record_ident(id.name.as_str()),
            TSTypeQueryExprName::QualifiedName(qn) => {
                if let Some((root, member)) = qualified_root_and_member(qn) {
                    self.record_qualified(root, member);
                }
            }
            _ => {}
        }
        if let Some(args) = &tq.type_arguments {
            self.visit_ts_type_parameter_instantiation(args);
        }
    }
}

pub(super) fn qualified_root_and_member<'a>(
    mut cur: &'a oxc_ast::ast::TSQualifiedName<'a>,
) -> Option<(&'a str, &'a str)> {
    loop {
        match &cur.left {
            TSTypeName::IdentifierReference(id) => {
                return Some((id.name.as_str(), cur.right.name.as_str()));
            }
            TSTypeName::QualifiedName(inner) => cur = inner.as_ref(),
            TSTypeName::ThisExpression(_) => return None,
        }
    }
}

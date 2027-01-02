//! A field read needs both a stable receiver and a scalar declaration.
//! Preserve the import binding until the prepared graph can identify its file.
mod arrays;
mod fields;
use super::{bindings::symbol, Collector, FileControls, Render};
pub(super) use fields::exported;
use fields::fields;
use no_mistakes_core::{
    ast::property_key_name,
    fx::{FxHashMap, FxHashSet},
};
use oxc_ast::{
    ast::{BindingPattern, Expression, FormalParameter, TSSignature, TSType, TSTypeName},
    AstKind,
};
use oxc_semantic::SymbolId;

#[derive(Default)]
pub(super) struct Labels {
    records: FxHashMap<SymbolId, Record>,
    arrays: FxHashMap<SymbolId, Record>,
}

#[derive(Clone)]
enum Record {
    Imported(String),
    Inline(FxHashSet<String>),
}

impl<'a> Collector<'_, '_, 'a> {
    fn label_members<'b>(&self, ty: &'b TSType<'a>) -> Option<&'b [TSSignature<'a>]> {
        let TSType::TSTypeReference(reference) = ty else {
            return match ty {
                TSType::TSTypeLiteral(t) => Some(&t.members),
                _ => None,
            };
        };
        let TSTypeName::IdentifierReference(id) = &reference.type_name else {
            return None;
        };
        let sym = symbol(self.scoping, id)?;
        if !self.scoping.symbol_redeclarations(sym).is_empty() {
            return None;
        }
        match self.nodes.kind(self.scoping.symbol_declaration(sym)) {
            AstKind::TSInterfaceDeclaration(i) => Some(&i.body.body),
            AstKind::TSTypeAliasDeclaration(a) => match &a.type_annotation {
                TSType::TSTypeLiteral(t) => Some(&t.members),
                _ => None,
            },
            _ => None,
        }
    }

    fn record_type(&self, ty: &TSType<'a>) -> Option<Record> {
        if let TSType::TSTypeReference(r) = ty {
            let TSTypeName::IdentifierReference(id) = &r.type_name else {
                return None;
            };
            let sym = symbol(self.scoping, id)?;
            if self.scoping.symbol_flags(sym).is_import()
                && self.scoping.symbol_redeclarations(sym).is_empty()
            {
                return Some(Record::Imported(id.name.to_string()));
            }
        }
        Some(Record::Inline(fields(self.label_members(ty)?)))
    }

    pub(super) fn label_parameter(&mut self, param: &FormalParameter<'a>) {
        let Some(annotation) = param
            .type_annotation
            .as_ref()
            .filter(|_| param.initializer.is_none())
        else {
            return;
        };
        let ty = &annotation.type_annotation;
        match &param.pattern {
            BindingPattern::BindingIdentifier(id) => self.bind_label(id.symbol_id(), ty),
            BindingPattern::ObjectPattern(obj) => {
                let Some(members) = self.label_members(ty) else {
                    return;
                };
                for prop in &obj.properties {
                    let BindingPattern::BindingIdentifier(id) = &prop.value else {
                        continue;
                    };
                    let Some(key) = property_key_name(&prop.key) else {
                        continue;
                    };
                    if prop.key.is_computed() || key == "children" {
                        continue;
                    }
                    let mut matches = members.iter().filter_map(|m| match m {
                        TSSignature::TSPropertySignature(p)
                            if !p.key.is_computed()
                                && property_key_name(&p.key).as_ref() == Some(&key) =>
                        {
                            Some(p)
                        }
                        _ => None,
                    });
                    if let (Some(p), None) = (matches.next(), matches.next()) {
                        if let Some(field) = &p.type_annotation {
                            self.bind_label(id.symbol_id(), &field.type_annotation);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn bind_label(&mut self, sym: SymbolId, ty: &TSType<'a>) {
        if let Some(element) = self.array_element_type(ty) {
            if let Some(record) = self.record_type(element) {
                self.labels.arrays.insert(sym, record);
            }
        } else if let Some(record) = self.record_type(ty) {
            self.bind_record_label(sym, record);
        }
    }

    fn bind_record_label(&mut self, sym: SymbolId, record: Record) {
        if self.scoping.symbol_is_mutated(sym)
            || !self.scoping.symbol_redeclarations(sym).is_empty()
        {
            return;
        }
        let safe = self.scoping.get_resolved_references(sym).all(|r| {
            let AstKind::StaticMemberExpression(m) = self.nodes.parent_kind(r.node_id()) else {
                return false;
            };
            !m.optional
                && matches!(
                    self.nodes.parent_kind(m.node_id.get()),
                    AstKind::JSXExpressionContainer(_)
                        | AstKind::BinaryExpression(_)
                        | AstKind::LogicalExpression(_)
                        | AstKind::ConditionalExpression(_)
                        | AstKind::StaticMemberExpression(_)
                )
        });
        if safe {
            self.labels.records.insert(sym, record);
        }
    }

    pub(super) fn label(&self, expr: &Expression<'_>) -> Option<Render> {
        let Expression::StaticMemberExpression(m) = expr else {
            return None;
        };
        let Expression::Identifier(id) = &m.object else {
            return None;
        };
        let field = m.property.name.as_str();
        match self.labels.records.get(&symbol(self.scoping, id)?)? {
            Record::Imported(local) => Some(Render::Field(local.clone(), field.to_owned())),
            Record::Inline(keys) => keys.contains(field).then_some(Render::Text),
        }
    }
}

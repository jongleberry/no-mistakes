//! Declared scalar inputs, including local record types. An assertion on
//! an expression is not an input contract.

mod reads;
use super::bindings::symbol;
use super::Collector;
use no_mistakes_core::{ast::property_key_name, fx::FxHashMap};
use oxc_ast::{
    ast::{BindingPattern, FormalParameter, TSSignature, TSType, TSTypeName},
    AstKind,
};
use oxc_semantic::SymbolId;

pub(super) fn scalar(ty: &TSType<'_>) -> bool {
    match ty {
        TSType::TSNumberKeyword(_)
        | TSType::TSStringKeyword(_)
        | TSType::TSBooleanKeyword(_)
        | TSType::TSBigIntKeyword(_)
        | TSType::TSNullKeyword(_)
        | TSType::TSUndefinedKeyword(_)
        | TSType::TSLiteralType(_)
        | TSType::TSTemplateLiteralType(_) => true,
        TSType::TSUnionType(union) => union.types.iter().all(scalar),
        _ => false,
    }
}

impl<'a> Collector<'_, '_, 'a> {
    pub(super) fn parameter(&mut self, param: &FormalParameter<'a>) {
        // Even an anonymous callback can receive arbitrary JSX as children.
        if let BindingPattern::ObjectPattern(pattern) = &param.pattern {
            for prop in &pattern.properties {
                if prop.key.as_expression().is_none()
                    && property_key_name(&prop.key).as_deref() == Some("children")
                {
                    if let BindingPattern::BindingIdentifier(id) = &prop.value {
                        self.child_inputs.insert(id.symbol_id());
                    }
                }
            }
        }
        if let Some(annotation) = &param.type_annotation {
            if param
                .initializer
                .as_ref()
                .is_none_or(|expr| self.primitive(expr, None))
            {
                self.bind_parameter(&param.pattern, &annotation.type_annotation);
            }
        }
    }

    fn declaration(&self, ty: &TSType<'a>) -> Option<AstKind<'a>> {
        let TSType::TSTypeReference(reference) = ty else {
            return None;
        };
        let TSTypeName::IdentifierReference(name) = &reference.type_name else {
            return None;
        };
        let id = symbol(self.scoping, name)?;
        self.scoping
            .symbol_redeclarations(id)
            .is_empty()
            .then(|| self.nodes.kind(self.scoping.symbol_declaration(id)))
    }

    // Expand one local alias at a time. A recursive field must consume a
    // destructuring step before the next record is opened.
    fn underlying<'b>(&self, ty: &'b TSType<'a>) -> &'b TSType<'a> {
        match self.declaration(ty) {
            Some(AstKind::TSTypeAliasDeclaration(alias)) => &alias.type_annotation,
            _ => ty,
        }
    }

    fn members<'b>(&self, ty: &'b TSType<'a>) -> Option<&'b [TSSignature<'a>]> {
        if let TSType::TSTypeLiteral(record) = ty {
            return Some(&record.members);
        }
        match self.declaration(ty) {
            Some(AstKind::TSInterfaceDeclaration(interface)) => Some(&interface.body.body),
            _ => None,
        }
    }

    fn bind_parameter(&mut self, pattern: &BindingPattern<'a>, ty: &TSType<'a>) {
        let ty = self.underlying(ty);
        if scalar(ty) {
            if let BindingPattern::BindingIdentifier(id) = pattern {
                if self.stable_parameter(id.symbol_id()) {
                    self.primitives.insert(id.symbol_id());
                }
            }
            return;
        }
        if let BindingPattern::BindingIdentifier(id) = pattern {
            if let Some(element) = self.array_element(ty) {
                self.bind_callback(id.symbol_id(), element);
                return;
            }
        }
        self.bind_record(pattern, ty);
    }

    fn bind_record(&mut self, pattern: &BindingPattern<'a>, ty: &TSType<'a>) {
        let parts = match ty {
            TSType::TSIntersectionType(intersection) => intersection.types.as_slice(),
            _ => std::slice::from_ref(ty),
        };
        let mut fields = FxHashMap::default();
        for part in parts {
            let Some(members) = self.members(part) else {
                return;
            };
            for (key, field) in members.iter().filter_map(field_type) {
                if key != "children" {
                    fields
                        .entry(key)
                        .and_modify(|ty| *ty = None)
                        .or_insert(Some(field));
                }
            }
        }
        match pattern {
            BindingPattern::BindingIdentifier(id)
                if self.stable_parameter(id.symbol_id())
                    && self.only_field_reads(id.symbol_id()) =>
            {
                for (name, ty) in fields {
                    if ty.is_some_and(|t| scalar(self.underlying(t))) {
                        self.fields.entry(id.symbol_id()).or_default().insert(name);
                    }
                }
            }
            BindingPattern::ObjectPattern(obj) => {
                for prop in &obj.properties {
                    if prop.key.as_expression().is_some() {
                        continue;
                    }
                    let Some(name) = property_key_name(&prop.key) else {
                        continue;
                    };
                    let Some(Some(field)) = fields.get(name.as_ref()) else {
                        continue;
                    };
                    let binding = match &prop.value {
                        BindingPattern::AssignmentPattern(default) => {
                            if !self.primitive(&default.right, None)
                                || !scalar(self.underlying(field))
                            {
                                continue;
                            }
                            &default.left
                        }
                        value => value,
                    };
                    self.bind_parameter(binding, field);
                }
            }
            _ => {}
        }
    }

    fn stable_parameter(&self, id: SymbolId) -> bool {
        !self.scoping.symbol_is_mutated(id) && self.scoping.symbol_redeclarations(id).is_empty()
    }
}

fn field_type<'s, 'a>(field: &'s TSSignature<'a>) -> Option<(String, &'s TSType<'a>)> {
    let TSSignature::TSPropertySignature(prop) = field else {
        return None;
    };
    if prop.key.as_expression().is_some() {
        return None;
    }
    Some((
        property_key_name(&prop.key)?.to_string(),
        &prop.type_annotation.as_ref()?.type_annotation,
    ))
}

use super::{ImportCollector, ValueType};
use oxc_ast::ast::{
    TSLiteral, TSType, TSTypeOperatorOperator, TSTypeQueryExprName, TSTypeReference,
};

impl ImportCollector {
    pub(super) fn utility_shape(
        &self,
        name: &str,
        reference: &TSTypeReference<'_>,
    ) -> Option<ValueType> {
        let root = name.split('.').next().unwrap_or(name);
        if self.type_binding_shadows(root)
            || self.imported_bindings.contains(root)
            || self.predeclared_imported_bindings.contains(root)
        {
            return None;
        }
        let params = &reference.type_arguments.as_ref()?.params;
        match name {
            "NonNullable" if !self.hoisted_non_nullable_type_import && params.len() == 1 => {
                Some(self.annotation_shape(&params[0]))
            }
            "Partial" | "Readonly" | "Required" if params.len() == 1 => Some(ValueType::Wrapper(
                Box::new(self.annotation_shape(&params[0])),
            )),
            "Pick" if params.len() == 2 => {
                let mut keys = Vec::new();
                collect_string_keys(&params[1], &mut keys)?;
                (!keys.is_empty())
                    .then(|| ValueType::Pick(Box::new(self.annotation_shape(&params[0])), keys))
            }
            _ => None,
        }
    }

    pub(super) fn keyof_shape(&self, operator: &oxc_ast::ast::TSTypeOperator<'_>) -> ValueType {
        if operator.operator != TSTypeOperatorOperator::Keyof {
            return ValueType::Unknown;
        }
        let Some(name) = typeof_name(&operator.type_annotation) else {
            return ValueType::Unknown;
        };
        if self
            .callee_binding_scope(&name)
            .is_none_or(|scope| scope == 0)
        {
            ValueType::Keyof(name)
        } else {
            ValueType::Unknown
        }
    }

    pub(super) fn object_values_name(
        &self,
        indexed: &oxc_ast::ast::TSIndexedAccessType<'_>,
    ) -> Option<String> {
        let object = typeof_name(&indexed.object_type)?;
        let TSType::TSTypeOperatorType(operator) = unwrap_parens(&indexed.index_type) else {
            return None;
        };
        if operator.operator != TSTypeOperatorOperator::Keyof {
            return None;
        }
        let index = typeof_name(&operator.type_annotation)?;
        (object == index
            && self
                .callee_binding_scope(&object)
                .is_none_or(|scope| scope == 0))
        .then_some(object)
    }
}

fn unwrap_parens<'a, 'b>(mut ty: &'b TSType<'a>) -> &'b TSType<'a> {
    while let TSType::TSParenthesizedType(inner) = ty {
        ty = &inner.type_annotation;
    }
    ty
}

fn typeof_name(ty: &TSType<'_>) -> Option<String> {
    let TSType::TSTypeQuery(query) = unwrap_parens(ty) else {
        return None;
    };
    match &query.expr_name {
        TSTypeQueryExprName::IdentifierReference(identifier) => Some(identifier.name.to_string()),
        _ => None,
    }
}

fn collect_string_keys(ty: &TSType<'_>, out: &mut Vec<String>) -> Option<()> {
    match unwrap_parens(ty) {
        TSType::TSLiteralType(literal) => {
            let TSLiteral::StringLiteral(value) = &literal.literal else {
                return None;
            };
            out.push(crate::ast::js_literal(value).into_owned());
            Some(())
        }
        TSType::TSUnionType(union) if !union.types.is_empty() => {
            for arm in &union.types {
                collect_string_keys(arm, out)?;
            }
            Some(())
        }
        _ => None,
    }
}

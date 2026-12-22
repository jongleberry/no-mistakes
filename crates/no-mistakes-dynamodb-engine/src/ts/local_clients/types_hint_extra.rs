impl TypeIndex<'_> {
    fn entry_pair_hint(&self, ty: &TSType<'_>, depth: usize) -> TypeHint {
        if depth >= MAX_TYPE_DEPTH {
            return TypeHint::default();
        }
        match ty {
            TSType::TSParenthesizedType(p) => self.entry_pair_hint(&p.type_annotation, depth + 1),
            TSType::TSTypeOperatorType(op) if op.operator == TSTypeOperatorOperator::Readonly => {
                self.entry_pair_hint(&op.type_annotation, depth + 1)
            }
            TSType::TSTupleType(tup) if tup.element_types.len() == 2 => {
                tuple_elem_type(&tup.element_types[1])
                    .map_or_else(TypeHint::default, |v| self.client_hint_at(v, depth + 1))
            }
            TSType::TSUnionType(u) => {
                let mut out = TypeHint::default();
                for t in &u.types {
                    out.merge(self.entry_pair_hint(t, depth + 1));
                }
                out
            }
            _ => TypeHint::default(),
        }
    }

    fn record_hint_at(&self, ty: &TSType<'_>, depth: usize) -> TypeHint {
        if let Some(res) = self.unwrap_compound(ty, depth, &Self::record_hint_at) {
            return res;
        }
        match ty {
            TSType::TSTypeLiteral(lit) => {
                let mut out = TypeHint::default();
                for member in &lit.members {
                    match member {
                        oxc_ast::ast::TSSignature::TSPropertySignature(p) => {
                            if let Some(ann) = &p.type_annotation {
                                out.merge(self.client_hint_at(&ann.type_annotation, depth + 1));
                            }
                        }
                        oxc_ast::ast::TSSignature::TSIndexSignature(idx) => {
                            out.merge(
                                self.client_hint_at(&idx.type_annotation.type_annotation, depth + 1),
                            );
                        }
                        _ => {}
                    }
                }
                out
            }
            TSType::TSTypeReference(r) => match &r.type_name {
                TSTypeName::IdentifierReference(id) if id.name == "Record" => r
                    .type_arguments
                    .as_ref()
                    .and_then(|args| args.params.get(1))
                    .map_or_else(TypeHint::default, |v| self.client_hint_at(v, depth + 1)),
                _ => TypeHint::default(),
            },
            _ => TypeHint::default(),
        }
    }

    fn client_array_hint_at(&self, ty: &TSType<'_>, depth: usize) -> TypeHint {
        if let Some(res) = self.unwrap_compound(ty, depth, &Self::client_array_hint_at) {
            return res;
        }
        match ty {
            TSType::TSArrayType(arr) => self.client_hint_at(&arr.element_type, depth + 1),
            TSType::TSTupleType(tup) => {
                let mut out = TypeHint::default();
                for el in &tup.element_types {
                    if let Some(inner) = tuple_elem_type(el) {
                        out.merge(self.client_hint_at(inner, depth + 1));
                    }
                }
                out
            }
            TSType::TSTypeReference(r) => match &r.type_name {
                TSTypeName::IdentifierReference(id)
                    if !self.is_shadowed(id.name.as_str())
                        && matches!(id.name.as_str(), "Array" | "ReadonlyArray" | "Iterable") =>
                {
                    Self::first_type_arg(r).map_or_else(TypeHint::default, |arg| {
                        self.client_hint_at(arg, depth + 1)
                    })
                }
                _ => TypeHint::default(),
            },
            _ => TypeHint::default(),
        }
    }

    fn prop_client_hint_at(&self, ty: &TSType<'_>, prop: &str, depth: usize) -> TypeHint {
        if depth >= MAX_TYPE_DEPTH {
            return TypeHint::default();
        }
        match ty {
            TSType::TSParenthesizedType(p) => {
                self.prop_client_hint_at(&p.type_annotation, prop, depth + 1)
            }
            TSType::TSTypeLiteral(lit) => {
                let mut out = TypeHint::default();
                for member in &lit.members {
                    if let oxc_ast::ast::TSSignature::TSPropertySignature(p) = member {
                        if crate::ts::literals::prop_key_name(&p.key).as_deref() == Some(prop) {
                            if let Some(ann) = &p.type_annotation {
                                out.merge(self.client_hint_at(&ann.type_annotation, depth + 1));
                            }
                        }
                    }
                }
                out
            }
            TSType::TSTypeReference(r) => {
                let TSTypeName::IdentifierReference(id) = &r.type_name else {
                    return TypeHint::default();
                };
                if r.type_arguments.is_none() && !self.is_shadowed(id.name.as_str()) {
                    if let Some(alias) = self.top_aliases.get(id.name.as_str()) {
                        return self.prop_client_hint_at(alias, prop, depth + 1);
                    }
                }
                TypeHint::default()
            }
            _ => TypeHint::default(),
        }
    }
}

fn tuple_elem_type<'t>(el: &'t TSTupleElement<'t>) -> Option<&'t TSType<'t>> {
    match el {
        TSTupleElement::TSNamedTupleMember(n) => Some(n.element_type.as_ts_type()?),
        TSTupleElement::TSOptionalType(o) => Some(&o.type_annotation),
        TSTupleElement::TSRestType(r) => Some(&r.type_annotation),
        other => other.as_ts_type(),
    }
}

fn qualified_query_path(q: &oxc_ast::ast::TSQualifiedName<'_>) -> Option<String> {
    let prefix = match &q.left {
        TSTypeName::IdentifierReference(id) => id.name.as_str().to_owned(),
        TSTypeName::QualifiedName(inner) => qualified_query_path(inner)?,
        _ => return None,
    };
    Some(format!("{prefix}.{}", q.right.name.as_str()))
}

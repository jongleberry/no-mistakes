impl TypeIndex<'_> {
    fn unwrap_compound(
        &self,
        ty: &TSType<'_>,
        depth: usize,
        f: &impl Fn(&Self, &TSType<'_>, usize) -> TypeHint,
    ) -> Option<TypeHint> {
        if depth >= MAX_TYPE_DEPTH {
            return Some(TypeHint::default());
        }
        match ty {
            TSType::TSParenthesizedType(p) => Some(f(self, &p.type_annotation, depth + 1)),
            TSType::TSTypeOperatorType(op) if op.operator == TSTypeOperatorOperator::Readonly => {
                Some(f(self, &op.type_annotation, depth + 1))
            }
            TSType::TSUnionType(u) => {
                let mut out = TypeHint::default();
                for t in &u.types {
                    out.merge(f(self, t, depth + 1));
                }
                Some(out)
            }
            TSType::TSIntersectionType(i) => {
                let mut out = TypeHint::default();
                for t in &i.types {
                    out.merge(f(self, t, depth + 1));
                }
                Some(out)
            }
            TSType::TSTypeReference(r) => self.unwrap_ref_compound(r, depth, f),
            _ => None,
        }
    }

    fn unwrap_ref_compound(
        &self,
        r: &TSTypeReference<'_>,
        depth: usize,
        f: &impl Fn(&Self, &TSType<'_>, usize) -> TypeHint,
    ) -> Option<TypeHint> {
        let TSTypeName::IdentifierReference(id) = &r.type_name else {
            return None;
        };
        let name = id.name.as_str();
        if Self::is_wrapper_utility(name) {
            return Some(
                Self::first_type_arg(r)
                    .map_or_else(TypeHint::default, |arg| f(self, arg, depth + 1)),
            );
        }
        if r.type_arguments.is_none() && !self.is_shadowed(name) {
            if let Some(alias) = self.top_aliases.get(name) {
                return Some(f(self, alias, depth + 1));
            }
        }
        None
    }

    fn client_hint_at(&self, ty: &TSType<'_>, depth: usize) -> TypeHint {
        if let Some(res) = self.unwrap_compound(ty, depth, &Self::client_hint_at) {
            return res;
        }
        match ty {
            TSType::TSTypeQuery(q) => self.type_query_hint(&q.expr_name),
            TSType::TSTypeReference(r) => self.type_ref_client_hint(&r.type_name),
            _ => TypeHint::default(),
        }
    }

    fn type_query_hint(&self, name: &TSTypeQueryExprName<'_>) -> TypeHint {
        match name {
            TSTypeQueryExprName::IdentifierReference(id) => {
                if self.imports.custom_wrappers.contains(id.name.as_str()) {
                    TypeHint::definite()
                } else if let Some(&bid) = self.bindings.get(&id.span.start) {
                    TypeHint::from_binding(bid)
                } else {
                    TypeHint::default()
                }
            }
            TSTypeQueryExprName::QualifiedName(qname) => {
                if qualified_query_path(qname)
                    .is_some_and(|p| self.imports.custom_wrappers.contains(&p))
                {
                    TypeHint::definite()
                } else {
                    TypeHint::default()
                }
            }
            _ => TypeHint::default(),
        }
    }

    fn type_ref_client_hint(&self, name: &TSTypeName<'_>) -> TypeHint {
        match name {
            TSTypeName::IdentifierReference(id)
                if !self.is_shadowed(id.name.as_str())
                    && self.imports.client_classes.contains(id.name.as_str()) =>
            {
                TypeHint::definite()
            }
            TSTypeName::QualifiedName(q) => {
                if let TSTypeName::IdentifierReference(ns) = &q.left {
                    if !self.is_shadowed(ns.name.as_str())
                        && self.imports.namespaces.contains(ns.name.as_str())
                        && is_client_symbol(q.right.name.as_str())
                    {
                        return TypeHint::definite();
                    }
                }
                TypeHint::default()
            }
            _ => TypeHint::default(),
        }
    }

    fn map_hint_at(&self, ty: &TSType<'_>, depth: usize) -> TypeHint {
        if let Some(res) = self.unwrap_compound(ty, depth, &Self::map_hint_at) {
            return res;
        }
        let TSType::TSTypeReference(r) = ty else {
            return TypeHint::default();
        };
        let TSTypeName::IdentifierReference(id) = &r.type_name else {
            return TypeHint::default();
        };
        let name = id.name.as_str();
        if self.is_shadowed(name) || !matches!(name, "Map" | "ReadonlyMap") {
            return TypeHint::default();
        }
        r.type_arguments
            .as_ref()
            .and_then(|args| args.params.get(1))
            .map_or_else(TypeHint::default, |val| self.client_hint_at(val, depth + 1))
    }

    fn entries_hint_at(&self, ty: &TSType<'_>, depth: usize) -> TypeHint {
        if let Some(res) = self.unwrap_compound(ty, depth, &Self::entries_hint_at) {
            return res;
        }
        match ty {
            TSType::TSArrayType(arr) => self.entry_pair_hint(&arr.element_type, depth + 1),
            TSType::TSTupleType(tup) => {
                let mut out = TypeHint::default();
                for el in &tup.element_types {
                    if let Some(inner) = tuple_elem_type(el) {
                        out.merge(self.entry_pair_hint(inner, depth + 1));
                    }
                }
                out
            }
            TSType::TSTypeReference(r) => {
                let TSTypeName::IdentifierReference(id) = &r.type_name else {
                    return TypeHint::default();
                };
                let name = id.name.as_str();
                if self.is_shadowed(name) {
                    return TypeHint::default();
                }
                if matches!(name, "Map" | "ReadonlyMap") {
                    return self.map_hint_at(ty, depth);
                }
                if matches!(
                    name,
                    "Array"
                        | "ReadonlyArray"
                        | "Iterable"
                        | "IterableIterator"
                        | "Set"
                        | "ReadonlySet"
                ) {
                    return Self::first_type_arg(r).map_or_else(TypeHint::default, |arg| {
                        self.entry_pair_hint(arg, depth + 1)
                    });
                }
                TypeHint::default()
            }
            _ => TypeHint::default(),
        }
    }
}

//! Resolve local JSDoc `@import` bindings (including `* as ns` member reads)
//! against collected JSDoc type payloads using `oxc`.
use super::collector::with_jsdoc_ts;
use super::{scan, JsdocSymbolImport};
use oxc_ast::ast::{Statement, TSIndexedAccessType, TSType, TSTypeName};
use std::collections::BTreeSet;

const TYPE_PREFIX: &str = "type T = ";
const TYPE_PREFIX_LEN: usize = TYPE_PREFIX.len();

pub(super) struct ImportedBinding {
    pub(super) index: usize,
    pub(super) local: String,
    pub(super) is_namespace: bool,
}

enum NamespaceRef {
    Member(String),
    Whole,
}

pub(super) fn resolve_imported_bindings(
    symbol_imports: &mut [JsdocSymbolImport],
    bindings: &[ImportedBinding],
    payloads: &[String],
) {
    for binding in bindings {
        if !binding.is_namespace {
            symbol_imports[binding.index].used_in_jsdoc = payloads
                .iter()
                .any(|payload| !scan::find_ident_offsets(payload, &binding.local).is_empty());
            continue;
        }
        let mut members = BTreeSet::new();
        let mut whole = false;
        let mut seen = false;
        for payload in payloads {
            for pos in scan::find_ident_offsets(payload, &binding.local) {
                seen = true;
                match parse_namespace_ref(&payload[pos..], &binding.local) {
                    NamespaceRef::Member(name) => {
                        members.insert(name);
                    }
                    NamespaceRef::Whole => whole = true,
                }
            }
        }
        symbol_imports[binding.index].used_in_jsdoc = seen;
        symbol_imports[binding.index].members = if whole {
            None
        } else {
            Some(members.into_iter().collect())
        };
    }
}

fn parse_namespace_ref(tail: &str, ns: &str) -> NamespaceRef {
    let fragment = format!("{TYPE_PREFIX}{tail}");
    let first = with_jsdoc_ts(&fragment, |program, first_diag, _| {
        namespace_ref_from_body(&program.body, ns)
            .map(Ok)
            .unwrap_or(Err(first_diag))
    });
    match first {
        Ok(found) => return found,
        Err(Some(offset))
            if offset > TYPE_PREFIX_LEN
                && offset < fragment.len()
                && fragment.is_char_boundary(offset) =>
        {
            if let Some(found) = try_namespace_ref(&fragment[..offset], ns) {
                return found;
            }
            if fragment[offset..].starts_with('<') {
                if let Some(before_dot) = fragment[..offset].trim_end().strip_suffix('.') {
                    if let Some(found) = try_namespace_ref(before_dot, ns) {
                        return found;
                    }
                }
            }
        }
        Err(_) => {}
    }
    NamespaceRef::Whole
}

fn try_namespace_ref(fragment: &str, ns: &str) -> Option<NamespaceRef> {
    with_jsdoc_ts(fragment, |program, _, _| {
        namespace_ref_from_body(&program.body, ns)
    })
}

fn namespace_ref_from_body(body: &[Statement<'_>], ns: &str) -> Option<NamespaceRef> {
    let Statement::TSTypeAliasDeclaration(alias) = body.first()? else {
        return None;
    };
    namespace_ref_from_type(&alias.type_annotation, ns)
}

fn namespace_ref_from_type(mut ty: &TSType<'_>, ns: &str) -> Option<NamespaceRef> {
    loop {
        match ty {
            TSType::TSParenthesizedType(p) => ty = &p.type_annotation,
            TSType::TSArrayType(a) => ty = &a.element_type,
            TSType::TSUnionType(u) => ty = u.types.first()?,
            TSType::TSIntersectionType(i) => ty = i.types.first()?,
            TSType::TSConditionalType(c) => ty = &c.check_type,
            TSType::JSDocNullableType(n) => ty = &n.type_annotation,
            TSType::JSDocNonNullableType(n) => ty = &n.type_annotation,
            TSType::TSIndexedAccessType(idx) => {
                if let Some(found) = indexed_namespace_ref(idx, ns) {
                    return Some(found);
                }
                ty = &idx.object_type;
            }
            TSType::TSTypeReference(tr) => return type_name_namespace_ref(&tr.type_name, ns),
            _ => return None,
        }
    }
}

fn indexed_namespace_ref(idx: &TSIndexedAccessType<'_>, ns: &str) -> Option<NamespaceRef> {
    let TSType::TSTypeReference(tr) = &idx.object_type else {
        return None;
    };
    let TSTypeName::IdentifierReference(id) = &tr.type_name else {
        return None;
    };
    if id.name.as_str() != ns {
        return None;
    }
    if let TSType::TSLiteralType(lit) = &idx.index_type {
        if let oxc_ast::ast::TSLiteral::StringLiteral(s) = &lit.literal {
            return Some(NamespaceRef::Member(
                no_mistakes_ts_facts::ast::js_literal(s).into_owned(),
            ));
        }
    }
    Some(NamespaceRef::Whole)
}

fn type_name_namespace_ref(name: &TSTypeName<'_>, ns: &str) -> Option<NamespaceRef> {
    match name {
        TSTypeName::IdentifierReference(id) => {
            (id.name.as_str() == ns).then_some(NamespaceRef::Whole)
        }
        TSTypeName::QualifiedName(qn) => {
            let mut cur = qn.as_ref();
            loop {
                match &cur.left {
                    TSTypeName::IdentifierReference(id) => {
                        return (id.name.as_str() == ns)
                            .then(|| NamespaceRef::Member(cur.right.name.to_string()));
                    }
                    TSTypeName::QualifiedName(inner) => cur = inner.as_ref(),
                    TSTypeName::ThisExpression(_) => return None,
                }
            }
        }
        TSTypeName::ThisExpression(_) => None,
    }
}

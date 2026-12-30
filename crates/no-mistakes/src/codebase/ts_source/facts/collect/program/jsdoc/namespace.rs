//! Resolve local JSDoc `@import` bindings (including `* as ns` member reads)
//! against collected JSDoc type payloads using `oxc`.
use super::collector::with_jsdoc_ts;
use super::namespace_visit::{qualified_root_and_member, BindingRefVisitor, BindingUsage};
use super::{scan, JsdocImportGap, JsdocSymbolImport};
use oxc_ast::ast::{Statement, TSIndexedAccessType, TSType, TSTypeName};
use oxc_ast_visit::Visit;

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
    gaps: &mut Vec<JsdocImportGap>,
    bindings: &[ImportedBinding],
    payloads: &[(u32, String)],
) {
    let mut usages = vec![BindingUsage::default(); bindings.len()];
    for &(line, ref payload) in payloads {
        if !bindings.iter().any(|b| payload.contains(&b.local)) {
            continue;
        }
        if !collect_parsed_payload(payload, bindings, &mut usages) {
            collect_fallback_payload(line, payload, bindings, &mut usages, gaps);
        }
    }
    for (binding, usage) in bindings.iter().zip(usages) {
        symbol_imports[binding.index].used_in_jsdoc = usage.seen;
        if binding.is_namespace {
            symbol_imports[binding.index].members = if usage.whole {
                None
            } else {
                Some(usage.members.into_iter().collect())
            };
        }
    }
}

fn collect_parsed_payload(
    payload: &str,
    bindings: &[ImportedBinding],
    usages: &mut [BindingUsage],
) -> bool {
    let fragment = format!("{TYPE_PREFIX}{payload}");
    with_jsdoc_ts(&fragment, |program, _, ok| {
        if !ok {
            return false;
        }
        let [Statement::TSTypeAliasDeclaration(alias)] = program.body.as_slice() else {
            return false;
        };
        let mut visitor = BindingRefVisitor::new(bindings, usages);
        visitor.visit_ts_type(&alias.type_annotation);
        true
    })
}

fn collect_fallback_payload(
    line: u32,
    payload: &str,
    bindings: &[ImportedBinding],
    usages: &mut [BindingUsage],
    gaps: &mut Vec<JsdocImportGap>,
) {
    let mut skipped_template_ref = false;
    for (bi, binding) in bindings.iter().enumerate() {
        let found = scan::scan_ident_offsets(payload, &binding.local);
        for pos in found.offsets {
            usages[bi].seen = true;
            if binding.is_namespace {
                match parse_namespace_ref(&payload[pos..], &binding.local) {
                    NamespaceRef::Member(name) => {
                        usages[bi].members.insert(name);
                    }
                    NamespaceRef::Whole => usages[bi].whole = true,
                }
            }
        }
        skipped_template_ref |= found.skipped_template_ident;
    }
    if skipped_template_ref && !gaps.iter().any(|g| g.line == line && g.text == *payload) {
        gaps.push(JsdocImportGap {
            line,
            text: payload.to_owned(),
        });
    }
}

fn parse_namespace_ref(tail: &str, ns: &str) -> NamespaceRef {
    let fragment = format!("{TYPE_PREFIX}{tail}");
    match with_jsdoc_ts(&fragment, |program, first_diag, _| {
        namespace_ref_from_body(&program.body, ns).ok_or(first_diag)
    }) {
        Ok(found) => found,
        Err(Some(offset)) => retry_namespace_ref(&fragment, offset, ns),
        Err(None) => NamespaceRef::Whole,
    }
}

fn retry_namespace_ref(fragment: &str, offset: usize, ns: &str) -> NamespaceRef {
    if !(offset > TYPE_PREFIX_LEN && offset < fragment.len() && fragment.is_char_boundary(offset)) {
        return NamespaceRef::Whole;
    }
    let cut = fragment[..offset]
        .trim_end()
        .strip_suffix('.')
        .filter(|_| fragment[offset..].starts_with('<'))
        .unwrap_or(&fragment[..offset]);
    try_namespace_ref(cut, ns).unwrap_or(NamespaceRef::Whole)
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

fn namespace_ref_from_type<'a>(mut ty: &'a TSType<'a>, ns: &str) -> Option<NamespaceRef> {
    loop {
        match ty {
            TSType::TSTypeReference(tr) => return type_name_namespace_ref(&tr.type_name, ns),
            TSType::TSIndexedAccessType(idx) => {
                if let Some(found) = indexed_namespace_ref(idx, ns) {
                    return Some(found);
                }
                ty = &idx.object_type;
            }
            _ => ty = super::collector_type::unwrap_leading_type(ty)?,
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
        TSTypeName::QualifiedName(qn) => qualified_root_and_member(qn)
            .filter(|(root, _)| *root == ns)
            .map(|(_, member)| NamespaceRef::Member(member.to_owned())),
        TSTypeName::ThisExpression(_) => None,
    }
}

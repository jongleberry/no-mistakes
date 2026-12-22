//! Tracks imported `as const` record lookups through `closed_values` so they
//! reuse local record indexing, finite-union key expansion, and correlation.

use super::{Arm, Node, ScopeVisitor};
use crate::embedded::helpers::{sentinel, ImportedSite, LiteralArg, SiteArg, SiteKind};
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{Expression, MemberExpression, StaticMemberExpression};
use oxc_span::GetSpan;

const MAX_RECORD_PATH: usize = 8;

#[derive(Clone)]
pub(super) struct Ref {
    pub(super) local: String,
    pub(super) namespace_member: Option<String>,
    pub(super) path: Vec<String>,
}

pub(in crate::embedded::walk) fn is_import_binding(visitor: &ScopeVisitor<'_>, name: &str) -> bool {
    !visitor.shadowed_locally(name)
        && (visitor.imported_names.contains(name) || visitor.constant_namespaces.contains(name))
}

pub(super) fn lookup_import(visitor: &ScopeVisitor<'_>, name: &str) -> Option<Vec<Arm>> {
    if visitor.shadowed_locally(name)
        || !visitor.imported_names.contains(name)
        || visitor.functions.imported_sql_tags().contains(name)
        || visitor.constant_namespaces.contains(name)
    {
        return None;
    }
    Some(vec![Arm {
        node: Node::ImportedRecord(Ref {
            local: name.to_owned(),
            namespace_member: None,
            path: Vec::new(),
        }),
        choices: Vec::new(),
        root: None,
        provenance: None,
        type_annotation: false,
    }])
}

pub(super) fn lookup_namespace_member(
    visitor: &ScopeVisitor<'_>,
    member: &StaticMemberExpression<'_>,
) -> Option<Vec<Arm>> {
    if member.optional {
        return None;
    }
    let Expression::Identifier(id) = unwrap_ts_wrappers(&member.object) else {
        return None;
    };
    let name = id.name.as_str();
    if visitor.shadowed_locally(name) || !visitor.constant_namespaces.contains(name) {
        return None;
    }
    Some(vec![Arm {
        node: Node::ImportedRecord(Ref {
            local: name.to_owned(),
            namespace_member: Some(member.property.name.to_string()),
            path: Vec::new(),
        }),
        choices: Vec::new(),
        root: None,
        provenance: None,
        type_annotation: false,
    }])
}

pub(super) fn select_step(record: &Ref, key: &Node) -> Option<Node> {
    if record.path.len() >= MAX_RECORD_PATH {
        return None;
    }
    let segment = match key {
        Node::Text(name) if name != "__proto__" => name.clone(),
        Node::Index(index) => index.to_string(),
        _ => return None,
    };
    let mut path = record.path.clone();
    path.push(segment);
    Some(Node::ImportedRecord(Ref {
        local: record.local.clone(),
        namespace_member: record.namespace_member.clone(),
        path,
    }))
}

pub(super) fn arm_sql(
    visitor: &ScopeVisitor<'_>,
    expr: &Expression<'_>,
    arm: &Arm,
) -> Option<String> {
    match &arm.node {
        Node::Text(sql) if !sql.contains('\0') && !sentinel::contains(sql) => Some(sql.clone()),
        Node::ImportedRecord(record) if !record.path.is_empty() && !arm.choices.is_empty() => {
            let start = expr.span().start;
            let line = byte_offset_to_line(visitor.source, start as usize);
            let args = record
                .path
                .iter()
                .map(|s| SiteArg::Literal(LiteralArg::bare(s.clone())))
                .collect();
            let index = visitor.imported_sites.borrow_mut().intern(
                start,
                ImportedSite {
                    local: record.local.clone(),
                    member: record.namespace_member.clone(),
                    kind: SiteKind::ConstRecord,
                    args,
                    value_used: true,
                    line,
                    constant: None,
                },
            );
            Some(sentinel::encode(index))
        }
        _ => None,
    }
}

pub(in crate::embedded::walk) fn poison_member_write(
    visitor: &mut ScopeVisitor<'_>,
    member: &MemberExpression<'_>,
) {
    let Some(root_name) = root_identifier_name(member.object()) else {
        return;
    };
    if is_import_binding(visitor, root_name) {
        visitor
            .poisoned_imported_records
            .insert(root_name.to_owned());
        return;
    }
    poison_imported_locals(visitor, root_name);
    let roots = visitor
        .literal_objects
        .closed
        .roots(&visitor.scopes, root_name);
    if !roots.is_empty() {
        visitor.poison_closed_roots(roots);
    }
}

pub(in crate::embedded::walk) fn poison_reference(visitor: &mut ScopeVisitor<'_>, name: &str) {
    if is_import_binding(visitor, name) {
        visitor.poisoned_imported_records.insert(name.to_owned());
    } else {
        poison_imported_locals(visitor, name);
    }
}

pub(in crate::embedded::walk) fn poison_imported_locals(
    visitor: &mut ScopeVisitor<'_>,
    name: &str,
) {
    if let Some(arms) = super::lookup(visitor, name) {
        for arm in arms {
            if let Node::ImportedRecord(record) = arm.node {
                visitor.poisoned_imported_records.insert(record.local);
            }
        }
    }
}

pub(in crate::embedded::walk) fn drop_poisoned_sites(
    visitor: &ScopeVisitor<'_>,
    sites: &mut [ImportedSite],
) {
    for site in sites {
        if site.kind == SiteKind::ConstRecord
            && visitor.poisoned_imported_records.contains(&site.local)
        {
            site.args.clear();
        }
    }
}

fn root_identifier_name<'a>(mut expr: &'a Expression<'a>) -> Option<&'a str> {
    loop {
        match unwrap_ts_wrappers(expr) {
            Expression::Identifier(id) => return Some(id.name.as_str()),
            Expression::StaticMemberExpression(member) => expr = &member.object,
            Expression::ComputedMemberExpression(member) => expr = &member.object,
            _ => return None,
        }
    }
}

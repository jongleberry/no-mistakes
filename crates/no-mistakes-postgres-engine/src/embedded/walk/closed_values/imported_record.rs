//! Tracks imported `as const` record lookups through `closed_values` so they
//! reuse local record indexing, finite-union key expansion, and correlation.

use super::{Arm, Node, ScopeVisitor};
use crate::embedded::helpers::{sentinel, ImportedSite, LiteralArg, SiteArg, SiteKind};
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{Expression, StaticMemberExpression};
use oxc_span::GetSpan;

#[path = "imported_record_escapes.rs"]
mod escapes;
pub(super) use escapes::record_escapes;
pub(in crate::embedded::walk) use escapes::{
    is_import_binding, poison_member_write, poison_reference, walk_runtime_export,
};

const MAX_RECORD_PATH: usize = 8;

#[derive(Clone)]
pub(super) struct Ref {
    pub(super) local: String,
    pub(super) namespace_member: Option<String>,
    pub(super) path: Vec<String>,
}

fn record_arm(local: String, namespace_member: Option<String>) -> Vec<Arm> {
    vec![Arm {
        node: Node::ImportedRecord(Ref {
            local,
            namespace_member,
            path: Vec::new(),
        }),
        choices: Vec::new(),
        root: None,
        provenance: None,
        type_annotation: false,
    }]
}

pub(super) fn lookup_import(visitor: &ScopeVisitor<'_>, name: &str) -> Option<Vec<Arm>> {
    if visitor.shadowed_locally(name)
        || !visitor.imported_names.contains(name)
        || visitor.functions.imported_sql_tags().contains(name)
        || visitor.constant_namespaces.contains(name)
    {
        return None;
    }
    Some(record_arm(name.to_owned(), None))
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
    Some(record_arm(
        name.to_owned(),
        Some(member.property.name.to_string()),
    ))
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
            let site = ImportedSite {
                local: record.local.clone(),
                member: record.namespace_member.clone(),
                kind: SiteKind::ConstRecord,
                args,
                value_used: true,
                line,
                constant: None,
                given: Vec::new(),
            };
            let index = visitor.imported_sites.borrow_mut().intern(start, site);
            Some(sentinel::encode(index))
        }
        _ => None,
    }
}

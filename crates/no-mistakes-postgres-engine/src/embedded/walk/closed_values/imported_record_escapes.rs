use super::{Arm, Node, ScopeVisitor};
use crate::embedded::helpers::ImportedRecordEscape;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ExportNamedDeclaration, Expression, MemberExpression, ModuleExportName};
use oxc_ast_visit::walk;

pub(in crate::embedded::walk) fn is_import_binding(visitor: &ScopeVisitor<'_>, name: &str) -> bool {
    !visitor.shadowed_locally(name)
        && (visitor.imported_names.contains(name) || visitor.constant_namespaces.contains(name))
}

pub(in crate::embedded::walk) fn walk_runtime_export<'a>(
    visitor: &mut ScopeVisitor<'a>,
    declaration: &ExportNamedDeclaration<'a>,
) {
    if declaration.export_kind.is_type() {
        return;
    }
    let reads = visitor.literal_objects.read_spans.len();
    for specifier in declaration
        .specifiers
        .iter()
        .filter(|s| !s.export_kind.is_type())
    {
        if let ModuleExportName::IdentifierReference(id) = &specifier.local {
            visitor.named_output(id);
            if is_import_binding(visitor, id.name.as_str()) {
                visitor.literal_objects.read_spans.push(id.span.start);
            }
        }
        walk::walk_export_specifier(visitor, specifier);
    }
    visitor.literal_objects.read_spans.truncate(reads);
}

pub(in crate::embedded::walk::closed_values) fn record_escapes(
    visitor: &mut ScopeVisitor<'_>,
    arms: &[Arm],
    conditional: bool,
) {
    for arm in arms {
        if let Node::ImportedRecord(record) = &arm.node {
            visitor
                .imported_record_escapes
                .insert(ImportedRecordEscape {
                    local: record.local.clone(),
                    member: record.namespace_member.clone(),
                    path: conditional.then(|| record.path.clone()),
                });
        }
    }
}

pub(in crate::embedded::walk) fn poison_member_write(
    visitor: &mut ScopeVisitor<'_>,
    member: &MemberExpression<'_>,
) {
    let Some((root_name, first_member)) = root_member_target(member) else {
        return;
    };
    if is_import_binding(visitor, root_name) {
        let member = visitor
            .constant_namespaces
            .contains(root_name)
            .then_some(first_member)
            .flatten();
        visitor
            .imported_record_escapes
            .insert(ImportedRecordEscape {
                local: root_name.to_owned(),
                member,
                path: None,
            });
        return;
    }
    if let Some(arms) = super::super::lookup(visitor, root_name) {
        record_escapes(visitor, &arms, false);
    }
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
        visitor
            .imported_record_escapes
            .insert(ImportedRecordEscape {
                local: name.to_owned(),
                member: None,
                path: None,
            });
    } else if let Some(arms) = super::super::lookup(visitor, name) {
        record_escapes(visitor, &arms, true);
    }
}

fn root_member_target<'a>(member: &'a MemberExpression<'a>) -> Option<(&'a str, Option<String>)> {
    let mut first = match member {
        MemberExpression::StaticMemberExpression(m) => Some(m.property.name.to_string()),
        _ => None,
    };
    let mut expr = member.object();
    loop {
        match unwrap_ts_wrappers(expr) {
            Expression::Identifier(id) => return Some((id.name.as_str(), first)),
            Expression::StaticMemberExpression(m) => {
                first = Some(m.property.name.to_string());
                expr = &m.object;
            }
            Expression::ComputedMemberExpression(m) => {
                first = None;
                expr = &m.object;
            }
            _ => return None,
        }
    }
}

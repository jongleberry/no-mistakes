use crate::schema_state::{
    SchemaPolicy, SchemaProvenance, SchemaRelation, SqlSchemaCreatePolicy,
    SqlSchemaRelationObject as Change,
};
use sqlparser::ast::AlterPolicyOperation;

pub(super) fn create(
    rel: &mut SchemaRelation,
    create: &SqlSchemaCreatePolicy,
    at: &SchemaProvenance,
) {
    rel.policies.insert(
        create.name.clone(),
        SchemaPolicy {
            command: create.command,
            permissive: create.permissive,
            roles: create.roles.clone(),
            using: create.using.as_ref().map(ToString::to_string),
            with_check: create.with_check.as_ref().map(ToString::to_string),
            using_ast: create.using.clone().map(Box::new),
            check_ast: create.with_check.clone().map(Box::new),
            comment: None,
            provenance: at.clone(),
        },
    );
}

pub(super) fn alter(rel: &mut SchemaRelation, name: &str, change: &AlterPolicyOperation) {
    match change {
        AlterPolicyOperation::Rename { new_name } => {
            if let Some(policy) = rel.policies.remove(name) {
                rel.policies
                    .insert(crate::idents::ident_key(new_name), policy);
            }
        }
        AlterPolicyOperation::Apply {
            to,
            using,
            with_check,
        } => {
            if let Some(policy) = rel.policies.get_mut(name) {
                if let Some(owners) = to {
                    policy.roles = owners.iter().map(ToString::to_string).collect();
                }
                if let Some(expr) = using {
                    policy.using = Some(expr.to_string());
                    policy.using_ast = Some(Box::new(expr.clone()));
                }
                if let Some(expr) = with_check {
                    policy.with_check = Some(expr.to_string());
                    policy.check_ast = Some(Box::new(expr.clone()));
                }
            }
        }
    }
}
pub(super) fn apply(rel: &mut SchemaRelation, change: &Change, at: &SchemaProvenance) {
    match change {
        Change::CreatePolicy(policy) => create(rel, policy, at),
        Change::AlterPolicy(name, change) => alter(rel, name, change),
        Change::DropPolicy(name) => {
            rel.policies.remove(name);
        }
        Change::RowSecurity {
            forced: true,
            value,
        } => rel.row_security_forced = *value,
        Change::RowSecurity {
            forced: false,
            value,
        } => rel.row_security_enabled = *value,
        Change::CommentTrigger(name, comment) => {
            if let Some(trigger) = rel.triggers.get_mut(name) {
                trigger.comment.clone_from(comment);
            }
        }
        Change::CommentPolicy(name, comment) => {
            if let Some(policy) = rel.policies.get_mut(name) {
                policy.comment.clone_from(comment);
            }
        }
        _ => unreachable!("these operations are applied to the relation tree"),
    }
}

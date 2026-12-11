//! File-wide safety of the module metadata used as path anchors.
use super::{member_mutations::member_assignment_target, Projector};
use oxc_ast::{
    ast::{BindingPattern, Expression},
    AstKind,
};

impl Projector<'_, '_> {
    pub(super) fn commonjs_paths_stable(&mut self) -> bool {
        *self.immutable.commonjs_paths.get_or_insert_with(|| {
            let scoping = self.semantic.scoping();
            ["__dirname", "__filename"].iter().all(|name| {
                scoping
                    .root_unresolved_references()
                    .get(&oxc_str::Ident::from(*name))
                    .is_none_or(|references| {
                        references
                            .iter()
                            .all(|reference| !scoping.get_reference(*reference).flags().is_write())
                    })
            })
        })
    }

    pub(super) fn module_meta_paths_stable(&mut self) -> bool {
        *self.immutable.module_meta_paths.get_or_insert_with(|| {
            let nodes = self.semantic.nodes();
            nodes
                .iter()
                .filter(|node| matches!(node.kind(), AstKind::ImportMeta(_)))
                .all(|meta| {
                    let Some(member) = nodes.ancestors(meta.id()).find(|node| {
                        !matches!(
                            node.kind(),
                            AstKind::ParenthesizedExpression(_)
                                | AstKind::TSAsExpression(_)
                                | AstKind::TSTypeAssertion(_)
                                | AstKind::TSNonNullExpression(_)
                                | AstKind::TSSatisfiesExpression(_)
                        )
                    }) else {
                        return false;
                    };
                    let path_property = match member.kind() {
                        AstKind::StaticMemberExpression(member) => {
                            is_module_path(member.property.name.as_str())
                        }
                        AstKind::ComputedMemberExpression(member) => {
                            match member.expression.get_inner_expression() {
                                Expression::StringLiteral(key) => {
                                    is_module_path(crate::ast::js_literal(key).as_ref())
                                }
                                _ => true,
                            }
                        }
                        AstKind::VariableDeclarator(declaration)
                            if matches!(declaration.id, BindingPattern::ObjectPattern(_)) =>
                        {
                            false
                        }
                        // An alias or an opaque use can mutate any metadata property.
                        _ => return false,
                    };
                    !path_property || !member_assignment_target(nodes, member.id())
                })
        })
    }
}

fn is_module_path(name: &str) -> bool {
    matches!(name, "dirname" | "filename" | "url")
}

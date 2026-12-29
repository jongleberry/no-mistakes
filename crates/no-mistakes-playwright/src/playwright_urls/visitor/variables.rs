use super::{project_base, Receivers};
use oxc_ast::ast::SimpleAssignmentTarget;
use oxc_semantic::{Scoping, SymbolId};

pub(super) fn written_symbol(
    target: &SimpleAssignmentTarget<'_>,
    scope: &Scoping,
) -> Option<SymbolId> {
    target
        .as_member_expression()
        .or_else(|| {
            target
                .get_expression()?
                .get_inner_expression()
                .as_member_expression()
        })
        .and_then(|member| project_base::stable_symbol(member.object(), scope))
}

impl Receivers {
    /// Keep registration identity separate from proof that the fixture uses
    /// the project's page. Only URL extraction needs the latter.
    pub(crate) fn remember_declaration(
        &mut self,
        declaration: &oxc_ast::ast::VariableDeclarator<'_>,
        scope: &Scoping,
        project: Option<&mut Self>,
    ) {
        use oxc_ast::ast::BindingPattern;
        let (BindingPattern::BindingIdentifier(binding), Some(init)) =
            (&declaration.id, &declaration.init)
        else {
            return;
        };
        let Some(id) = binding.symbol_id.get() else {
            return;
        };
        let value = init.get_inner_expression();
        self.remember(id, value, scope);
        if project_base::derived_test(value, self, scope, false) {
            self.direct.push(id);
            if let Some(project) = project {
                if project_base::derived_test(value, project, scope, true) {
                    project.direct.push(id);
                }
            }
        }
    }
}

use super::super::super::Collector;
use oxc_ast::AstKind;
use oxc_semantic::SymbolId;

impl Collector<'_, '_> {
    pub(super) fn is_uninitialized_local_var(&self, symbol: SymbolId) -> bool {
        let nodes = self.bindings.semantic.nodes();
        let decl_id = self.bindings.semantic.scoping().symbol_declaration(symbol);
        let AstKind::VariableDeclarator(decl) = nodes.kind(decl_id) else {
            return false;
        };
        if decl.init.is_some() {
            return false;
        }
        let parent_id = nodes.parent_id(decl_id);
        let AstKind::VariableDeclaration(var_decl) = nodes.kind(parent_id) else {
            return false;
        };
        !var_decl.declare
            && !matches!(
                nodes.parent_kind(parent_id),
                AstKind::ForInStatement(_) | AstKind::ForOfStatement(_) | AstKind::TSModuleBlock(_)
            )
    }

    pub(super) fn is_always_truthy_decl(&self, symbol: SymbolId) -> bool {
        let nodes = self.bindings.semantic.nodes();
        let decl_id = self.bindings.semantic.scoping().symbol_declaration(symbol);
        match nodes.kind(decl_id) {
            AstKind::Function(func) => !func.declare,
            AstKind::Class(class) => !class.declare,
            _ => false,
        }
    }

    pub(super) fn is_unknown_runtime_binding(&self, symbol: SymbolId) -> bool {
        let nodes = self.bindings.semantic.nodes();
        let decl_id = self.bindings.semantic.scoping().symbol_declaration(symbol);
        match nodes.kind(decl_id) {
            AstKind::FormalParameter(_)
            | AstKind::FormalParameterRest(_)
            | AstKind::CatchParameter(_) => true,
            AstKind::VariableDeclarator(decl) if decl.init.is_none() => {
                let parent_id = nodes.parent_id(decl_id);
                let AstKind::VariableDeclaration(var_decl) = nodes.kind(parent_id) else {
                    return false;
                };
                var_decl.declare
                    || matches!(
                        nodes.parent_kind(parent_id),
                        AstKind::ForInStatement(_)
                            | AstKind::ForOfStatement(_)
                            | AstKind::TSModuleBlock(_)
                    )
            }
            _ => false,
        }
    }
}

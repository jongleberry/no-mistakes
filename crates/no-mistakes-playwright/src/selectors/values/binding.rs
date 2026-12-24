use super::{writes, Access, Resolver};
use oxc_ast::ast::{BindingPattern, Expression};
use oxc_ast::AstKind;
use oxc_syntax::symbol::SymbolId;

impl<'a> Resolver<'_, 'a> {
    pub(super) fn symbol(&mut self, symbol: SymbolId, access: &Access) -> Vec<String> {
        let key = (symbol, access.clone());
        if self.visiting.contains(&key) {
            return Vec::new();
        }
        self.visiting.push(key);
        let values = self
            .imported(symbol, access)
            .unwrap_or_else(|| self.local(symbol, access));
        self.visiting.pop();
        values
    }

    fn imported(&mut self, symbol: SymbolId, access: &Access) -> Option<Vec<String>> {
        let semantic = self.file.semantic();
        let declaration = semantic.scoping().symbol_declaration(symbol);
        let exported = match semantic.nodes().kind(declaration) {
            AstKind::ImportSpecifier(specifier) => {
                crate::ast::module_export_name(&specifier.imported).to_string()
            }
            AstKind::ImportDefaultSpecifier(_) => "default".to_string(),
            _ => return None,
        };
        let AstKind::ImportDeclaration(import) = semantic.nodes().parent_kind(declaration) else {
            return None;
        };
        let specifier = crate::ast::js_literal(&import.source);
        Some((self.import)(&specifier, &exported, access))
    }

    fn local(&mut self, symbol: SymbolId, access: &Access) -> Vec<String> {
        let semantic = self.file.semantic();
        if matches!(access, Access::Value) {
            return self.assigned_values(symbol);
        }
        // A rebound name may hold anything, and so may a changed object.
        if writes::is_rebound(semantic, symbol)
            || (!matches!(access, Access::Call) && writes::has_member_write(semantic, symbol))
        {
            return Vec::new();
        }
        let mut values = Vec::new();
        for declaration in semantic.scoping().symbol_declarations(symbol) {
            match semantic.nodes().kind(declaration) {
                AstKind::Function(function) if matches!(access, Access::Call) => {
                    values.extend(self.returns(function));
                }
                _ => {
                    if let Some(init) = self.initializer(declaration, symbol) {
                        values.extend(self.expression(init, access));
                    }
                }
            }
        }
        values
    }

    /// The initializer of `const name = ...`; a destructured name has none of its own.
    pub(super) fn initializer(
        &self,
        declaration: oxc_syntax::node::NodeId,
        symbol: SymbolId,
    ) -> Option<&'a Expression<'a>> {
        let AstKind::VariableDeclarator(declarator) =
            self.file.semantic().nodes().kind(declaration)
        else {
            return None;
        };
        match &declarator.id {
            BindingPattern::BindingIdentifier(id) if id.symbol_id.get() == Some(symbol) => {
                declarator.init.as_ref()
            }
            _ => None,
        }
    }

    /// The initializer and every assignment. One assignment that is not a
    /// string leaves the whole binding unknown.
    fn assigned_values(&mut self, symbol: SymbolId) -> Vec<String> {
        let semantic = self.file.semantic();
        let Some(assignments) = writes::assignments(semantic, symbol) else {
            return Vec::new();
        };
        let mut values = Vec::new();
        for declaration in semantic.scoping().symbol_declarations(symbol) {
            if let Some(init) = self.initializer(declaration, symbol) {
                values.extend(self.expression(init, &Access::Value));
            }
        }
        for assigned in assignments {
            if writes::is_no_value(assigned) {
                continue;
            }
            let assigned = self.expression(assigned, &Access::Value);
            if assigned.is_empty() {
                return Vec::new();
            }
            values.extend(assigned);
        }
        values
    }
}

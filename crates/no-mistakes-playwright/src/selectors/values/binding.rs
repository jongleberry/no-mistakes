use super::expression::unwrap;
use super::origin::{at_most, distinct};
use super::{writes, Access, Resolver, StaticValue};
use no_mistakes_ts_analysis::playwright_selectors::Certainty;
use oxc_ast::ast::{BindingPattern, Expression};
use oxc_ast::AstKind;
use oxc_syntax::symbol::SymbolId;

impl<'a> Resolver<'_, 'a> {
    pub(super) fn symbol(&mut self, symbol: SymbolId, access: &Access) -> Vec<StaticValue> {
        let key = (symbol, access.clone());
        if let Some((values, gap)) = self.memo.get(&key) {
            self.gap |= *gap;
            return values.clone();
        }
        if self.visiting.contains(&key) {
            return Vec::new();
        }
        self.visiting.push(key.clone());
        let outer = std::mem::take(&mut self.gap);
        let mut values = match self.imported(symbol, access) {
            Some(values) if values.is_empty() => self.unread(),
            Some(values) => values,
            None => self.local(symbol, access),
        };
        self.visiting.pop();
        distinct(&mut values);
        self.memo.insert(key, (values.clone(), self.gap));
        self.gap |= outer;
        values
    }

    fn imported(&mut self, symbol: SymbolId, access: &Access) -> Option<Vec<StaticValue>> {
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

    /// Whether the name is declared at the top level of its module, where any
    /// code may write it at any time.
    pub(super) fn is_module_level(&self, symbol: SymbolId) -> bool {
        let scoping = self.file.semantic().scoping();
        scoping.symbol_scope_id(symbol) == scoping.root_scope_id()
    }

    fn local(&mut self, symbol: SymbolId, access: &Access) -> Vec<StaticValue> {
        let writes = self.file.writes(symbol);
        let module = self.is_module_level(symbol);
        let rebound = !writes.assigned.is_empty();
        if matches!(access, Access::Value) {
            let mut values = self.assigned_values(symbol);
            // Any code may write a module's name before or after this read.
            if module && rebound {
                self.gap = true;
                at_most(&mut values, Certainty::Partial);
            }
            return values;
        }
        // A written member only hides a read of one named member; any member may
        // still be one of the literal's.
        if writes.replaced() || (matches!(access, Access::Member(_)) && writes.member) {
            return self.unread();
        }
        let semantic = self.file.semantic();
        let mut values = Vec::new();
        for declaration in semantic.scoping().symbol_declarations(symbol) {
            match semantic.nodes().kind(declaration) {
                AstKind::Function(function) if matches!(access, Access::Call) => {
                    values.extend(self.returns(function));
                }
                _ => match self.initializer(declaration, symbol).map(unwrap) {
                    // After `MAP.key = x`, `MAP[k]` may no longer give that literal.
                    Some(Expression::ObjectExpression(object))
                        if module && matches!(access, Access::Members) =>
                    {
                        values.extend(self.any_member(object, &writes.keys));
                    }
                    Some(init) => values.extend(self.expression(init, access)),
                    None => self.gap = true,
                },
            }
        }
        // The name may hold something else by now.
        if rebound {
            self.gap = true;
            at_most(&mut values, Certainty::Partial);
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

    /// The initializer and every assignment. A write that always runs and is
    /// not a string leaves the whole binding unknown; a conditional one only
    /// adds what it may assign.
    fn assigned_values(&mut self, symbol: SymbolId) -> Vec<StaticValue> {
        let writes = self.file.writes(symbol);
        let semantic = self.file.semantic();
        let mut values = Vec::new();
        let mut declared = false;
        for declaration in semantic.scoping().symbol_declarations(symbol) {
            if let Some(init) = self.initializer(declaration, symbol) {
                declared = true;
                values.extend(self.expression(init, &Access::Value));
            }
        }
        // A parameter, a destructured name or a function takes its value from elsewhere.
        self.gap |= !declared && writes.assigned.is_empty();
        for write in &writes.assigned {
            if write.value.is_some_and(writes::is_no_value) {
                continue;
            }
            let assigned = match write.value {
                Some(value) => self.expression(value, &Access::Value),
                None => self.unread(),
            };
            if assigned.is_empty() && write.always {
                return Vec::new();
            }
            values.extend(assigned);
        }
        values
    }
}

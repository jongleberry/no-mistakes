use super::expression::unwrap;
use super::origin::{at_most, distinct, one_of_members};
use super::sources::Source;
use super::{writes, Access, Resolver, StaticValue};
use crate::facts::static_exports::hidden_member;
use no_mistakes_ts_analysis::playwright_selectors::Certainty;
use oxc_ast::ast::{BindingPattern, Expression};
use oxc_ast::AstKind;
use oxc_syntax::node::NodeId;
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
        let imported = self.imported(symbol, access);
        let imported_member =
            imported.is_some() && matches!(access, Access::Member(_) | Access::Key(_));
        let mut values = match imported {
            Some(values) if values.is_empty() => self.unread(),
            Some(values) => values,
            None => self.local(symbol, access),
        };
        // An escaped object may be written through an alias, including
        // in the importer where the exporter cannot see that write.
        if !matches!(access, Access::Value) {
            let writes = self.file.writes(symbol);
            if imported_member && writes.escaped {
                at_most(&mut values, Certainty::Partial);
            }
            if writes.member || writes.escaped {
                for value in &mut values {
                    value.conditional = true;
                }
            }
        }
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
        // A written member only hides a read of one named member; any member may
        // still be one of the literal's.
        if matches!(access, Access::Member(_)) && writes.member {
            return self.unread();
        }
        if let (Access::Key(key), true) = (access, writes.member) {
            let mut any = self.local(symbol, &Access::Members);
            hidden_member(&mut any, &self.binding(symbol), key);
            self.gap = true;
            return any;
        }
        let module = self.is_module_level(symbol);
        let (mut values, maybe) = self.in_order(symbol, |resolver, source| match source {
            Source::Declared(declaration) => resolver.declared_values(declaration, symbol, access),
            Source::Written(Some(value)) if writes::is_no_value(value) => Vec::new(),
            Source::Written(Some(value)) => resolver.source(value, symbol, access),
            Source::Written(None) => resolver.unread(),
        });
        if matches!(access, Access::Members) && writes.member {
            one_of_members(&mut values, self.binding(symbol));
        }
        // Any code may write a module's name before or after this read. A
        // function or an object that a write may have changed is as unsure.
        let written = module && !writes.assigned.is_empty();
        if maybe || !writes.assigned.is_empty() {
            for value in &mut values {
                value.conditional = true;
            }
        }
        if written || (maybe && !matches!(access, Access::Value)) {
            self.gap = true;
            at_most(&mut values, Certainty::Partial);
        }
        values
    }

    fn declared_values(
        &mut self,
        declaration: NodeId,
        symbol: SymbolId,
        access: &Access,
    ) -> Vec<StaticValue> {
        match self.file.semantic().nodes().kind(declaration) {
            AstKind::Function(function) if matches!(access, Access::Call) => self.returns(function),
            _ => match self.initializer(declaration, symbol) {
                Some(init) => self.source(init, symbol, access),
                None => {
                    if let (Access::Value, Some((object, key))) =
                        (access, self.destructured(declaration, symbol))
                    {
                        return self.expression(object, &Access::Member(key));
                    }
                    // A parameter, a nested destructured name or a function takes its
                    // value from elsewhere. `let name;` has only its writes.
                    let written = !self.file.writes(symbol).assigned.is_empty();
                    self.gap |= !(written && matches!(access, Access::Value));
                    Vec::new()
                }
            },
        }
    }

    fn source(
        &mut self,
        expression: &Expression<'a>,
        symbol: SymbolId,
        access: &Access,
    ) -> Vec<StaticValue> {
        match unwrap(expression) {
            // After `MAP.key = x`, `MAP[k]` may no longer give that literal.
            Expression::ObjectExpression(object)
                if self.is_module_level(symbol) && matches!(access, Access::Members) =>
            {
                let writes = self.file.writes(symbol);
                self.any_member(object, &writes.keys)
            }
            other => self.expression(other, access),
        }
    }

    /// `IDS` and `save` for the name in `const { save: name } = IDS`.
    fn destructured(
        &self,
        declaration: NodeId,
        symbol: SymbolId,
    ) -> Option<(&'a Expression<'a>, String)> {
        let AstKind::VariableDeclarator(declarator) =
            self.file.semantic().nodes().kind(declaration)
        else {
            return None;
        };
        let BindingPattern::ObjectPattern(pattern) = &declarator.id else {
            return None;
        };
        let property = pattern.properties.iter().find(|property| {
            matches!(&property.value, BindingPattern::BindingIdentifier(id)
                if id.symbol_id.get() == Some(symbol))
        })?;
        Some((
            declarator.init.as_ref()?,
            property.key.static_name()?.as_str()?.to_string(),
        ))
    }

    /// The initializer of `const name = ...`; a destructured name has none of its own.
    pub(super) fn initializer(
        &self,
        declaration: NodeId,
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
}

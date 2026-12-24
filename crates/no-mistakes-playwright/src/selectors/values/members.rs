use super::expression::unwrap;
use super::object::{certain_members, is_written};
use super::origin::{at_most, distinct};
use super::{Access, Resolver, StaticValue};
use no_mistakes_ts_analysis::playwright_selectors::Certainty;
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{Expression, ObjectExpression};
use oxc_syntax::symbol::SymbolId;

/// The strings of each member by key, and those of any member.
type ExportMembers = (FxHashMap<String, Vec<StaticValue>>, Vec<StaticValue>);

impl<'a> Resolver<'_, 'a> {
    /// The members of the object behind a name, following `const A = B`. A
    /// written member leaves no named member certain.
    pub(super) fn export_members(&mut self, symbol: SymbolId) -> ExportMembers {
        let mut members = FxHashMap::<String, Vec<StaticValue>>::default();
        let mut all = Vec::new();
        let writes = self.file.writes(symbol);
        let key = (symbol, Access::Members);
        if writes.replaced() || self.visiting.contains(&key) {
            return (members, all);
        }
        self.visiting.push(key);
        let semantic = self.file.semantic();
        let written = if self.is_module_level(symbol) {
            writes.keys.clone()
        } else {
            FxHashSet::default()
        };
        for declaration in semantic.scoping().symbol_declarations(symbol) {
            let Some(init) = self.initializer(declaration, symbol).map(unwrap) else {
                continue;
            };
            let (found, values) = match init {
                Expression::ObjectExpression(object) => self.literal_members(object, &written),
                Expression::Identifier(identifier) => identifier
                    .reference_id
                    .get()
                    .and_then(|reference| semantic.scoping().get_reference(reference).symbol_id())
                    .map_or_else(ExportMembers::default, |next| self.export_members(next)),
                _ => continue,
            };
            for (name, found) in found {
                members.entry(name).or_default().extend(found);
            }
            all.extend(values);
        }
        self.visiting.pop();
        if writes.member {
            members.clear();
        }
        if !writes.assigned.is_empty() {
            at_most(&mut all, Certainty::Partial);
            for values in members.values_mut() {
                at_most(values, Certainty::Partial);
            }
        }
        distinct(&mut all);
        (members, all)
    }

    /// Reads each property of an object literal once. Each member is kept on
    /// its own, so each is a query of its own.
    pub(super) fn literal_members(
        &mut self,
        object: &ObjectExpression<'a>,
        written: &FxHashSet<String>,
    ) -> ExportMembers {
        let mut all = Vec::new();
        let members = certain_members(object, |property| {
            let values = self.fresh().expression(&property.value, &Access::Value);
            if !property.key.is_computed() {
                let mut any = values.clone();
                if is_written(&property.key, written) {
                    at_most(&mut any, Certainty::Partial);
                }
                all.append(&mut any);
            }
            values
        });
        distinct(&mut all);
        (members, all)
    }
}

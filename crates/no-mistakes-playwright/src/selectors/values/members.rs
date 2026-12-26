use super::expression::unwrap;
use super::object::{is_written, named_members};
use super::origin::{at_most, distinct, one_of_members};
use super::sources::{Source, Strings};
use super::{Access, Resolver, StaticValue};
use no_mistakes_ts_analysis::playwright_selectors::Certainty;
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{Expression, ObjectExpression};
use oxc_syntax::symbol::SymbolId;

/// The strings of each member by key, and those of any member.
#[derive(Default)]
pub(super) struct ExportMembers {
    pub named: FxHashMap<String, Vec<StaticValue>>,
    pub all: Vec<StaticValue>,
    pub has_accessor: bool,
}

impl Strings for ExportMembers {
    fn add(&mut self, other: Self) {
        for (name, found) in other.named {
            self.named.entry(name).or_default().extend(found);
        }
        self.all.extend(other.all);
        self.has_accessor |= other.has_accessor;
    }

    fn uncertain(&mut self) {
        for values in self.named.values_mut() {
            at_most(values, Certainty::Partial);
        }
        at_most(&mut self.all, Certainty::Partial);
    }
}

impl<'a> Resolver<'_, 'a> {
    /// The members of the object behind a name, following `const A = B`. A
    /// written member leaves no named member certain.
    pub(super) fn export_members(&mut self, symbol: SymbolId) -> ExportMembers {
        let key = (symbol, Access::Members);
        if self.visiting.contains(&key) {
            return ExportMembers::default();
        }
        self.visiting.push(key);
        let writes = self.file.writes(symbol);
        let module = self.is_module_level(symbol);
        let written = if module {
            writes.keys.clone()
        } else {
            FxHashSet::default()
        };
        let (mut found, maybe): (ExportMembers, bool) =
            self.in_order(symbol, |resolver, source| {
                let expression = match source {
                    Source::Declared(declaration) => resolver.initializer(declaration, symbol),
                    Source::Written(value) => value,
                };
                expression.map_or_else(ExportMembers::default, |expression| {
                    resolver.members_of(expression, &written)
                })
            });
        self.visiting.pop();
        if writes.member {
            found.named.clear();
            one_of_members(&mut found.all, self.binding(symbol));
        }
        if writes.escaped || maybe || (module && !writes.assigned.is_empty()) {
            found.uncertain();
        }
        distinct(&mut found.all);
        found
    }

    fn members_of(
        &mut self,
        expression: &Expression<'a>,
        written: &FxHashSet<String>,
    ) -> ExportMembers {
        match unwrap(expression) {
            Expression::ObjectExpression(object) => self.literal_members(object, written),
            Expression::Identifier(identifier) => self
                .symbol_of(identifier)
                .map_or_else(ExportMembers::default, |next| self.export_members(next)),
            _ => ExportMembers::default(),
        }
    }

    /// Reads each property of an object literal once. Each member is kept on
    /// its own, so each is a query of its own.
    pub(super) fn literal_members(
        &mut self,
        object: &ObjectExpression<'a>,
        written: &FxHashSet<String>,
    ) -> ExportMembers {
        let mut all = Vec::new();
        let (mut named, has_accessor) = named_members(object, |property| {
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
        if object.properties.len() > 1 {
            one_of_members(&mut all, self.file.place(object.span.start));
        }
        if has_accessor {
            for values in named.values_mut() {
                at_most(values, Certainty::Partial);
            }
        }
        ExportMembers {
            named,
            all,
            has_accessor,
        }
    }
}

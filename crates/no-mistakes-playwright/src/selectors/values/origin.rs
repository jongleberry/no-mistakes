//! Where one of several possible strings came from. Two calls of one helper, or
//! two reads of one map, say nothing about each other.

use super::imports::PENDING_PREFIX;
use super::{Resolver, StaticValue};
use no_mistakes_ts_analysis::playwright_selectors::Origin;
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_ast::ast::{Argument, CallExpression, IdentifierReference};
use oxc_syntax::symbol::SymbolId;

/// Keeps the first of each string. A plain read of a string, or a second source
/// for it, makes it count against every other occurrence.
pub(super) fn distinct(values: &mut Vec<StaticValue>) {
    let mut kept = Vec::<StaticValue>::with_capacity(values.len());
    let mut seen = FxHashMap::<String, usize>::default();
    for value in values.drain(..) {
        let Some(&index) = seen.get(&value.text) else {
            seen.insert(value.text.clone(), kept.len());
            kept.push(value);
            continue;
        };
        let first = &mut kept[index];
        let source = |value: &StaticValue| value.origin.as_ref().map(|o| o.source.clone());
        if source(first) != source(&value) {
            first.origin = None;
        }
        if value.needs.is_empty() {
            first.needs.clear();
        }
    }
    *values = kept;
}

pub(super) fn is_pending(value: &StaticValue) -> bool {
    value.text.starts_with(PENDING_PREFIX)
}

/// Marks the results of one evaluation at `site`. One possible string stays
/// plain; a deferred import waits for its file to say how many there are.
pub(super) fn evaluated(values: &mut [StaticValue], source: &str, site: &str) {
    let several = values.len() > 1;
    for value in values {
        let pending = is_pending(value);
        match &mut value.origin {
            Some(origin) => origin.site = site.to_string(),
            None if several || pending => {
                value.origin = Some(Origin {
                    source: if several { source } else { "" }.to_string(),
                    site: site.to_string(),
                });
            }
            None => {}
        }
    }
}

/// What a helper with parameters returns through an import stands only when the
/// import has a value, as when the file is read at once.
pub(super) fn require_imports(values: &mut [StaticValue]) {
    let mut needed: Vec<String> = values
        .iter()
        .flat_map(|value| {
            let own = is_pending(value).then(|| value.text.clone());
            value.needs.iter().cloned().chain(own)
        })
        .collect();
    needed.sort();
    needed.dedup();
    for value in values {
        value.needs.clone_from(&needed);
    }
}

impl<'a> Resolver<'_, 'a> {
    /// The binding behind a name, the same wherever it is read from.
    pub(super) fn binding(&self, symbol: SymbolId) -> String {
        let offset = self.file.semantic().scoping().symbol_span(symbol).start;
        self.file.place(offset)
    }

    pub(super) fn binding_of(&mut self, identifier: &IdentifierReference<'a>) -> String {
        let scoping = self.file.semantic().scoping();
        identifier
            .reference_id
            .get()
            .and_then(|reference| scoping.get_reference(reference).symbol_id())
            .map_or_else(String::new, |symbol| self.binding(symbol))
    }

    /// Calls whose arguments are all equal literals are one evaluation,
    /// wherever they are written.
    pub(super) fn call_site(&self, call: &CallExpression<'a>) -> String {
        let literals: Option<Vec<String>> = call.arguments.iter().map(literal).collect();
        match literals {
            Some(literals) => format!("={}", literals.join(",")),
            None => self.file.place(call.span.start),
        }
    }
}

fn literal(argument: &Argument<'_>) -> Option<String> {
    Some(match argument {
        Argument::StringLiteral(literal) => format!("{:?}", literal.value.as_str()),
        Argument::NumericLiteral(literal) => literal.value.to_string(),
        Argument::BooleanLiteral(literal) => literal.value.to_string(),
        Argument::NullLiteral(_) => "null".to_string(),
        _ => return None,
    })
}

//! Where one of several possible strings came from. Two calls of one helper, or
//! two reads of one map, say nothing about each other.

use super::expression::unwrap;
use super::imports::PENDING_PREFIX;
use super::leaves::string_of;
use super::{Resolver, StaticValue};
use no_mistakes_ts_analysis::playwright_selectors::{Certainty, Origin};
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_ast::ast::{Argument, CallExpression, Expression, IdentifierReference};
use oxc_ast::AstKind;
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
        first.conditional |= value.conditional;
        let source = |value: &StaticValue| value.origin.as_ref().map(|o| o.source.clone());
        if source(first) != source(&value) {
            first.origin = None;
        }
        if value.needs.is_empty() {
            first.needs.clear();
        }
        first.certainty = first.certainty.min(value.certainty);
    }
    *values = kept;
}

/// A computed read of an object with several members may give another one each
/// time, also when only one of them is a string that can be read.
pub(super) fn one_of_members(values: &mut [StaticValue], object: String) {
    if let [value] = values {
        value.origin.get_or_insert_with(|| Origin {
            source: object,
            site: String::new(),
        });
    }
}

pub(super) fn at_most(values: &mut [StaticValue], certainty: Certainty) {
    for value in values {
        value.certainty = value.certainty.max(certainty);
    }
}

pub(super) fn is_pending(value: &StaticValue) -> bool {
    value.text.starts_with(PENDING_PREFIX)
}

/// Marks the results of one evaluation. The only possible string stays plain; a
/// deferred import waits for its file to say how many there are. `site` is
/// given the site a value already has, which for what an import gives names
/// the function that declares it.
pub(super) fn evaluated(values: &mut [StaticValue], source: &str, site: impl Fn(&str) -> String) {
    let several = values.len() > 1
        || values
            .iter()
            .any(|value| value.certainty != Certainty::Sure);
    for value in values {
        let pending = is_pending(value);
        match &mut value.origin {
            Some(origin) => origin.site = site(&origin.site),
            None if several || pending => {
                value.origin = Some(Origin {
                    source: if several { source } else { "" }.to_string(),
                    site: site(""),
                });
            }
            None => {}
        }
    }
}

/// What a helper with parameters returns is known in full only when each import
/// it may return has a value, as when the file is read at once.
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

    pub(super) fn symbol_of(&self, identifier: &IdentifierReference<'a>) -> Option<SymbolId> {
        let scoping = self.file.semantic().scoping();
        let reference = identifier.reference_id.get()?;
        scoping.get_reference(reference).symbol_id()
    }

    /// The binding a name stands for, through `const A = B`. An import is
    /// declared in another file, so it has none here: its values name it.
    pub(super) fn declared(&self, mut symbol: SymbolId) -> Option<String> {
        let mut seen = Vec::new();
        while !seen.contains(&symbol) {
            seen.push(symbol);
            let semantic = self.file.semantic();
            let declaration = semantic.scoping().symbol_declaration(symbol);
            if matches!(
                semantic.nodes().kind(declaration),
                AstKind::ImportSpecifier(_) | AstKind::ImportDefaultSpecifier(_)
            ) {
                return None;
            }
            match self.initializer(declaration, symbol).map(unwrap) {
                Some(Expression::Identifier(next)) => match self.symbol_of(next) {
                    Some(next) => symbol = next,
                    None => break,
                },
                _ => break,
            }
        }
        Some(self.binding(symbol))
    }

    pub(super) fn binding_of(&mut self, identifier: &IdentifierReference<'a>) -> String {
        self.symbol_of(identifier)
            .and_then(|symbol| self.declared(symbol))
            .unwrap_or_default()
    }
}

/// The arguments of a call, when every one is a literal. The same function
/// called with equal ones is the same evaluation, wherever it is written.
pub(super) fn literals(call: &CallExpression<'_>) -> Option<String> {
    let literals: Option<Vec<String>> = call.arguments.iter().map(literal).collect();
    literals.map(|literals| literals.join(","))
}

fn literal(argument: &Argument<'_>) -> Option<String> {
    if let Some(text) = argument.as_expression().and_then(string_of) {
        return Some(format!("{text:?}"));
    }
    Some(match argument {
        Argument::NumericLiteral(literal) => literal.value.to_string(),
        Argument::BooleanLiteral(literal) => literal.value.to_string(),
        Argument::NullLiteral(_) => "null".to_string(),
        _ => return None,
    })
}

//! Policies whose header is not a string literal beside them: the header name is
//! a constant, or the policy is kept in one. Where such a value is sent decides
//! whether the browser enforces it, so it is held apart from the other policies.
mod flow;
mod names;
mod places;
mod senders;
mod taker;
mod uses;

use super::super::findings::{HeldPolicy, Sender};
use super::super::CollectedOrigins;
use super::csp_strings::{try_collect_array, CspExprResult};
use super::scopes::LexicalScopes;
use super::OriginVisitor;
use flow::Flow;
use no_mistakes_ts_analysis::text::line_number;
use no_mistakes_ts_facts::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::{static_property_key_name, unwrap_ts_wrappers};
use oxc_ast::ast::{ArrayExpression, BindingPattern, Expression, ObjectPropertyKind, Program};
use oxc_ast::AstKind;
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::SemanticBuilder;
use oxc_span::{GetSpan, Span};
use oxc_syntax::symbol::SymbolId;
use places::Places;
use std::sync::Arc;
use taker::assigned_symbol;

/// The expressions and functions whose policies are held, with their sender.
#[derive(Default)]
pub(super) struct Held(FxHashMap<Span, Sender>);

impl Held {
    pub(super) fn build(program: &Program<'_>, source: &str, module: &LexicalScopes) -> Self {
        let mut held = Self::default();
        // Every directive that the rule reads has this in its name.
        if !source.contains("-src") && !source.contains("-SRC") {
            return held;
        }
        let semantic = SemanticBuilder::new()
            .with_build_nodes(true)
            .build(program)
            .semantic;
        let places = Places::find(&semantic, module);
        if !places.any_unproven() {
            return held;
        }
        let mut flow = Flow::new(&semantic, &places);
        for symbol in semantic.scoping().symbol_ids() {
            held.add_symbol(symbol, &places, &mut flow);
        }
        for node in semantic.nodes().iter() {
            let AstKind::AssignmentExpression(assignment) = node.kind() else {
                continue;
            };
            if let Some(symbol) = assigned_symbol(&semantic, &assignment.left) {
                let sender = flow.symbol_uses(symbol, None).sender();
                held.add(assignment.right.span(), sender, &places);
            }
        }
        held.0.extend(places.held());
        held
    }

    fn add(&mut self, span: Span, sender: Option<Sender>, places: &Places) {
        // A value that sets an enforced header itself is left unheld and enforced directly.
        if let Some(sender) = sender.filter(|_| !places.enforces_within(span)) {
            self.0.insert(span, sender);
        }
    }

    fn add_symbol(&mut self, symbol: SymbolId, places: &Places, flow: &mut Flow<'_, '_>) {
        let init = match flow.declaration(symbol) {
            AstKind::Function(function) => {
                let sender = flow.symbol_uses(symbol, None).sender();
                return self.add(function.span, sender, places);
            }
            AstKind::VariableDeclarator(declarator) => match (&declarator.id, &declarator.init) {
                (BindingPattern::BindingIdentifier(_), Some(init)) => init,
                _ => return,
            },
            _ => return,
        };
        if let Some(sender) = flow.symbol_uses(symbol, None).sender() {
            if !matches!(sender, Sender::Unknown) {
                return self.add(init.span(), Some(sender), places);
            }
        }
        let Expression::ObjectExpression(object) = unwrap_ts_wrappers(init) else {
            let sender = flow.symbol_uses(symbol, None).sender();
            return self.add(init.span(), sender, places);
        };
        // `policies.reportOnly` reads one property, so each has its own sender.
        for property in &object.properties {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                continue;
            };
            let Some(key) = static_property_key_name(&property.key) else {
                continue;
            };
            let sender = flow.symbol_uses(symbol, Some(&key)).sender();
            self.add(property.value.span(), sender, places);
        }
    }

    /// Whether a held value lies inside `span`, so that the policies in it cannot
    /// be read as one. A name that may be no header at all does not prevent that.
    fn within(&self, span: Span) -> bool {
        self.0.iter().any(|(held, sender)| {
            let is_header = match sender {
                Sender::Named { is_header, .. } => *is_header,
                Sender::Pair { .. } => false,
                Sender::ReportOnly | Sender::Unknown => true,
            };
            is_header && *held != span && span.contains_inclusive(*held)
        })
    }
}

impl OriginVisitor<'_> {
    /// Whether an array or call at `span` can be read as one policy value.
    pub(super) fn reads_whole(&self, span: Span) -> bool {
        self.csp_depth == 0 && !self.held.within(span)
    }

    /// Visits the value at `span` and holds back the policies in it when their
    /// header is report-only or not known yet.
    pub(super) fn visit_held(&mut self, span: Span, visit: impl FnOnce(&mut Self)) {
        let Some(sender) = self.held.0.get(&span).cloned() else {
            return visit(self);
        };
        let mut outer = CollectedOrigins::default();
        self.collected.swap_policies(&mut outer);
        visit(self);
        self.collected.swap_policies(&mut outer);
        let collected = outer;
        if !collected.has_policies() {
            return;
        }
        if matches!(sender, Sender::ReportOnly) {
            self.collected.csp_report_only += 1;
            return;
        }
        self.hold(span, sender, collected);
    }

    fn hold(&mut self, span: Span, sender: Sender, collected: CollectedOrigins) {
        self.collected.held_policies.push(HeldPolicy {
            line: line_number(self.source, span.start),
            sender,
            collected,
        });
    }

    pub(super) fn visit_array(&mut self, array: &ArrayExpression<'_>) {
        self.visit_pair_value(array);
        let result = if self.reads_whole(array.span) {
            let arrays = Arc::clone(&self.arrays);
            let (source, scopes) = (self.source, &self.scopes);
            try_collect_array(array, source, &mut self.collected, &arrays, scopes)
        } else {
            CspExprResult::Ignored
        };
        self.apply_csp_result(result, |this| walk::walk_array_expression(this, array));
    }

    /// Reads the value of a `[NAME, value]` pair on its own. The visitor reads the
    /// array too, and the name decides later which of the two counts.
    fn visit_pair_value(&mut self, array: &ArrayExpression<'_>) {
        let Some(Sender::Pair { name, .. }) = self.held.0.get(&array.span) else {
            return;
        };
        let name = name.clone();
        let value = array.elements.last().and_then(|it| it.as_expression());
        let Some(value) = value.filter(|_| self.csp_depth == 0) else {
            return;
        };
        let outer = std::mem::take(&mut self.collected);
        self.visit_expression(value);
        let collected = std::mem::replace(&mut self.collected, outer);
        if collected.has_policies() {
            self.hold(value.span(), Sender::Pair { name, list: false }, collected);
        }
    }
}

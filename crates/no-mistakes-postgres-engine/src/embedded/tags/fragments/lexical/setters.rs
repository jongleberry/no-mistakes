//! Project only observed property writes from a local function onto its
//! actual arguments. Passing data to an opaque call supplies no write.
mod methods;
mod targets;
use super::results::WritePaths;
use super::{Binding, FragmentBindings, Key, Read, Source};
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::ast::property_key_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::{
    ast::{Argument, BindingPattern, Expression, ObjectPropertyKind},
    AstKind,
};
use oxc_span::{GetSpan, Span};
pub(super) use targets::Selector;

#[derive(Clone, Copy, Default)]
pub(super) struct Invocation {
    pub(super) function: Option<Span>,
    pub(super) end: u32,
    pub(super) whole: bool,
}

#[derive(Clone)]
pub(super) struct ArgumentPath {
    callee: Binding,
    pub(super) index: usize,
    pub(super) open: bool,
    pub(super) collection: bool,
    pub(super) site: Invocation,
    pub(super) copied: Option<usize>,
    pub(super) prefix: Vec<Selector>,
}

impl ArgumentPath {
    pub(super) fn new(callee: Binding, index: usize, site: Invocation) -> Self {
        Self {
            callee,
            index,
            open: false,
            collection: false,
            site,
            copied: None,
            prefix: Vec::new(),
        }
    }
}

impl FragmentBindings {
    pub(super) fn register_setter(&mut self, kind: AstKind<'_>, names: &FxHashMap<u32, Binding>) {
        let assigned = names.get(&kind.span().start).cloned();
        let (callee, params) = match kind {
            AstKind::Function(f) => (
                assigned.or_else(|| f.id.as_ref().map(|id| self.declaration(id.span.start))),
                &f.params,
            ),
            AstKind::ArrowFunctionExpression(f) => (assigned, &f.params),
            _ => return,
        };
        let Some(callee) = callee else { return };
        self.setter_parameters(callee, params);
    }

    pub(in crate::embedded::tags::fragments) fn setter_parameters(
        &mut self,
        callee: Binding,
        params: &oxc_ast::ast::FormalParameters<'_>,
    ) {
        let parameters = params
            .items
            .iter()
            .map(|param| match &param.pattern {
                BindingPattern::BindingIdentifier(id) => self.declaration(id.span.start),
                pattern => Binding::Literal(pattern.span().start),
            })
            .collect();
        if let Some(rest) = &params.rest {
            let binding = match &rest.rest.argument {
                BindingPattern::BindingIdentifier(id) => self.declaration(id.span.start),
                pattern => Binding::Literal(pattern.span().start),
            };
            self.calls.rest.insert(callee.clone(), binding);
        }
        self.calls.parameters.insert(callee, parameters);
    }

    pub(super) fn assign_fields(
        &mut self,
        callee: &Expression<'_>,
        args: &[Argument<'_>],
        site: Invocation,
    ) {
        if self.offsets.contains_key(&callee.span().start) {
            return;
        }
        let Some(target) = args
            .first()
            .and_then(Argument::as_expression)
            .and_then(Read::of)
        else {
            return;
        };
        let key = self.key(&target);
        for arg in args.iter().skip(1) {
            let Some(Expression::ObjectExpression(object)) =
                arg.as_expression().map(unwrap_ts_wrappers)
            else {
                self.calls.assignments.push((
                    key.clone(),
                    Invocation {
                        whole: true,
                        ..site
                    },
                ));
                continue;
            };
            for property in &object.properties {
                let mut path = key.clone();
                if let ObjectPropertyKind::ObjectProperty(prop) = property {
                    if Source::of(&prop.value).plain(self) {
                        continue;
                    }
                    if let Some(name) = property_key_name(&prop.key) {
                        path.1 = path.1.property(&name);
                    }
                }
                let whole = path == key;
                self.calls
                    .assignments
                    .push((path, Invocation { whole, ..site }));
            }
        }
    }

    pub(super) fn project_writes(&mut self, mut pending: Vec<(Key, Invocation)>) -> WritePaths {
        let callers = self.caller_targets();
        let mut paths = WritePaths::default();
        let mut seen = FxHashMap::<Binding, FxHashSet<(Binding, bool)>>::default();
        while let Some((key, site)) = pending.pop() {
            for path in self.projections(key, true).into_iter().flatten() {
                if let Some(args) = callers.get(path.root()) {
                    // Recursion can grow a fresh suffix on every edge. Widen
                    // to the whole parameter once field tracking saturates.
                    let fields = seen.entry(path.root().clone()).or_default();
                    let wide = fields.len() >= 256;
                    let path = if wide { path.root().clone() } else { path };
                    if wide {
                        if fields.insert((path, false)) {
                            for (arg, actual) in args {
                                pending.push((
                                    actual.clone(),
                                    Invocation {
                                        whole: true,
                                        ..arg.site
                                    },
                                ));
                            }
                        }
                    } else if fields.insert((path.clone(), site.whole)) {
                        targets::forward(path, site.whole, args, &mut pending);
                    }
                } else if matches!(path.root(), Binding::Literal(_)) {
                    paths.record(path, site.function, site.end);
                }
            }
        }
        paths
    }
}

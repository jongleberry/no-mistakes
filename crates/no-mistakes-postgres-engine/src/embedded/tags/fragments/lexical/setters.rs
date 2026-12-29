//! Project only observed property writes from a local function onto its
//! actual arguments. Passing data to an opaque call supplies no write.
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
    pub(super) prefix: Vec<String>,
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
        let parameters = params
            .items
            .iter()
            .map(|param| match &param.pattern {
                BindingPattern::BindingIdentifier(id) => self.declaration(id.span.start),
                pattern => Binding::Literal(pattern.span().start),
            })
            .collect();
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
                self.calls.assignments.push((path, site));
            }
        }
    }

    pub(super) fn project_writes(&mut self, mut pending: Vec<(Key, Invocation)>) -> WritePaths {
        let mut callers: FxHashMap<Binding, Vec<(ArgumentPath, Key)>> = FxHashMap::default();
        for (arg, actual) in std::mem::take(&mut self.calls.arguments) {
            let Some((_, callee)) = self.receiver((false, arg.callee.clone())) else {
                continue;
            };
            let Some(params) = self.calls.parameters.get(&callee) else {
                continue;
            };
            let count = if arg.open { params.len() } else { 1 };
            for param in params.iter().skip(arg.index).take(count) {
                callers
                    .entry(param.clone())
                    .or_default()
                    .push((arg.clone(), actual.clone()));
            }
        }
        let mut paths = WritePaths::default();
        let mut seen = FxHashMap::<Binding, FxHashSet<(Binding, bool)>>::default();
        while let Some((key, site)) = pending.pop() {
            for path in self.projections(key, true).into_iter().flatten() {
                if let Some(args) = callers.get(path.root()) {
                    // Recursion can grow a fresh suffix on every edge. Widen
                    // to the whole parameter once field tracking saturates.
                    let fields = seen.entry(path.root().clone()).or_default();
                    let path = if fields.len() >= 256 {
                        path.root().clone()
                    } else {
                        path
                    };
                    if fields.insert((path.clone(), site.whole)) {
                        forward(path, site.whole, args, &mut pending);
                    }
                } else if matches!(path.root(), Binding::Literal(_)) {
                    paths.record(path, site.function, site.end);
                }
            }
        }
        paths
    }
}

fn forward(
    mut path: Binding,
    whole: bool,
    args: &[(ArgumentPath, Key)],
    pending: &mut Vec<(Key, Invocation)>,
) {
    let mut fields = Vec::new();
    while let Binding::Property(parent, name) = path {
        fields.push(name);
        path = *parent;
    }
    fields.reverse();
    for (arg, actual) in args {
        let Some(suffix) = fields.strip_prefix(arg.prefix.as_slice()) else {
            continue;
        };
        // Replacing a wrapper slot does not mutate the object it held.
        if (!whole && suffix.is_empty() && !arg.prefix.is_empty())
            || arg
                .copied
                .is_some_and(|depth| fields.len() + usize::from(whole) <= depth + 1)
        {
            continue;
        }
        let mut actual = actual.clone();
        for field in suffix.iter().take_while(|_| !arg.collection) {
            actual.1 = actual.1.property(field);
        }
        pending.push((
            actual,
            Invocation {
                whole: whole || arg.collection,
                ..arg.site
            },
        ));
    }
}

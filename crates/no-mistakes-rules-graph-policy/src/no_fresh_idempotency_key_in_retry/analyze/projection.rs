//! A default applies before the next property lookup, in the binding's scope.
use crate::no_fresh_idempotency_key_in_retry::facts::{ExprFact, FnFacts, Parameter, Projection};
use std::borrow::Cow;

impl Parameter {
    pub(in super::super) fn value<'a>(&self, source: &'a ExprFact) -> Cow<'a, ExprFact> {
        // Object rest keeps the projected container, minus the named bindings.
        match (&self.rest_exclusions, source) {
            (Some(excluded), ExprFact::Object(props)) => Cow::Owned(ExprFact::Object(
                props
                    .iter()
                    .filter(|(name, _)| !excluded.contains(name))
                    .cloned()
                    .collect(),
            )),
            _ => Cow::Borrowed(source),
        }
    }
}

impl Projection {
    pub(in super::super) fn project<'a>(
        &'a self,
        input: &'a ExprFact,
    ) -> Vec<(&'a ExprFact, bool)> {
        let mut sources = vec![(input, false)];
        let mut defaults = self.defaults.iter().peekable();
        for depth in 0..=self.path.len() {
            if let Some((_, fallback)) = defaults.next_if(|(at, _)| *at == depth) {
                let mut possible = false;
                sources.retain(|(value, _)| {
                    let selection = Selection::for_input(value);
                    possible |= selection != Selection::Skipped;
                    selection != Selection::Selected
                });
                if possible {
                    sources.push((fallback, true));
                }
            }
            if let Some(key) = self.path.get(depth) {
                for (value, _) in &mut sources {
                    *value = match (key, &**value) {
                        (Some(key), ExprFact::Object(props)) => props
                            .iter()
                            .rev()
                            .find(|(name, _)| key == name)
                            .map_or(&ExprFact::Undefined, |(_, value)| value),
                        // Selecting a property can yield undefined even when
                        // the container itself is definitely present.
                        (_, ExprFact::OpaqueContainer(value)) => value,
                        (_, opaque @ (ExprFact::Opaque(_) | ExprFact::Binding { .. })) => opaque,
                        _ => &ExprFact::Unknown,
                    };
                }
            }
        }
        sources
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Selection {
    Selected,
    Skipped,
    Possible,
}

impl Selection {
    fn for_input(input: &ExprFact) -> Self {
        match input {
            ExprFact::CallbackArg { value, .. } => Self::for_input(value),
            ExprFact::Undefined => Self::Selected,
            ExprFact::Falsy
            | ExprFact::Defined
            | ExprFact::Null
            | ExprFact::Object(_)
            | ExprFact::OpaqueContainer(_)
            | ExprFact::FnRef(_) => Self::Skipped,
            _ => Self::Possible,
        }
    }
}

impl super::env::Env {
    pub(super) fn select_defaults(
        &mut self,
        func: &FnFacts,
        arguments: Option<(&[ExprFact], Option<usize>)>,
    ) {
        for site in &func.defaults {
            let owned = match (&site.local, arguments) {
                (None, Some((args, None))) if site.rest => Some(rest_args_object(args, site.index)),
                _ => None,
            };
            let input = if let Some(ref obj) = owned {
                obj
            } else {
                match (&site.local, arguments) {
                    (Some(value), _) => value,
                    (_, Some((args, spread)))
                        if !site.rest && spread.is_none_or(|start| site.index < start) =>
                    {
                        args.get(site.index).unwrap_or(&ExprFact::Undefined)
                    }
                    _ => &ExprFact::Unknown,
                }
            };
            let selection = site
                .projection
                .project(input)
                .into_iter()
                .map(|(source, _)| Selection::for_input(source))
                .reduce(|a, b| if a == b { a } else { Selection::Possible })
                .unwrap_or(Selection::Possible);
            self.defaults.push((site.range.clone(), selection));
        }
    }

    pub(super) fn selection(&self, offset: u32) -> Selection {
        let mut result = Selection::Selected;
        for (range, selection) in &self.defaults {
            if range.contains(&offset) {
                if *selection == Selection::Skipped {
                    return Selection::Skipped;
                }
                result = *selection;
            }
        }
        result
    }
}

pub(super) fn rest_args_object(args: &[ExprFact], start: usize) -> ExprFact {
    ExprFact::Object(
        args.get(start..)
            .unwrap_or(&[])
            .iter()
            .enumerate()
            .map(|(i, expr)| (i.to_string(), expr.clone()))
            .collect(),
    )
}

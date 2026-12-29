//! Match argument paths against the fields written by a setter.
use super::{ArgumentPath, Binding, FragmentBindings, FxHashMap, Invocation, Key};

#[derive(Clone)]
pub(in crate::embedded::tags::fragments::lexical) enum Selector {
    Name(String),
    From(usize),
}

impl Selector {
    pub(in crate::embedded::tags::fragments::lexical) fn index(index: usize, open: bool) -> Self {
        if open {
            Self::From(index)
        } else {
            Self::Name(index.to_string())
        }
    }
    fn matches(&self, field: &str) -> bool {
        match self {
            Self::Name(name) => name == field,
            Self::From(start) => field.parse::<usize>().is_ok_and(|index| index >= *start),
        }
    }
}

impl FragmentBindings {
    pub(super) fn caller_targets(&mut self) -> FxHashMap<Binding, Vec<(ArgumentPath, Key)>> {
        let mut callers: FxHashMap<Binding, Vec<(ArgumentPath, Key)>> = FxHashMap::default();
        for (arg, actual) in std::mem::take(&mut self.calls.arguments) {
            let Some((_, callee)) = self.receiver((false, arg.callee.clone())) else {
                continue;
            };
            let Some(params) = self.calls.parameters.get(&callee) else {
                continue;
            };
            if let Some(rest) = self.calls.rest.get(&callee) {
                if arg.open || arg.index >= params.len() {
                    let mut item = arg.clone();
                    item.prefix.insert(
                        0,
                        Selector::index(arg.index.saturating_sub(params.len()), arg.open),
                    );
                    item.copied = item.copied.map(|depth| depth + 1);
                    callers
                        .entry(rest.clone())
                        .or_default()
                        .push((item, actual.clone()));
                }
            }
            let count = if arg.open { params.len() } else { 1 };
            for param in params.iter().skip(arg.index).take(count) {
                callers
                    .entry(param.clone())
                    .or_default()
                    .push((arg.clone(), actual.clone()));
            }
        }
        callers
    }
}

pub(super) fn forward(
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
        if !arg
            .prefix
            .iter()
            .enumerate()
            .all(|(i, selector)| fields.get(i).is_some_and(|name| selector.matches(name)))
        {
            continue;
        }
        let suffix = &fields[arg.prefix.len()..];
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

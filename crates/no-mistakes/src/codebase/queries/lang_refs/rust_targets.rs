use crate::codebase::lang_frontends::rust_members::items::{Definition, Form, Usage};

pub(super) fn targets(
    defs: &[&Definition],
    usage: &Usage,
    aliases: impl Fn(&str, &str) -> bool,
) -> (Vec<usize>, bool) {
    let form = &usage.form;
    let owner = match form {
        Form::GenericMember => None,
        Form::Implementation(o) => Some(o),
        Form::Method(o) | Form::Path(o) => o.as_ref(),
    };
    let exact: Vec<_> = defs
        .iter()
        .enumerate()
        .filter(|(_, d)| {
            if matches!(form, Form::Implementation(_)) && same_trait(d, usage) {
                return true;
            }
            d.owner
                .as_ref()
                .or(d.module.as_ref())
                .is_some_and(|o| owner.is_some_and(|n| n == o || aliases(o, n)))
                && (!matches!(form, Form::Implementation(_)) || d.trait_member)
                && (!matches!(form, Form::Method(_)) || d.receiver)
        })
        .map(|(i, _)| i)
        .collect();
    if !exact.is_empty() {
        let uncertain = exact.len() > 1;
        return (exact, uncertain);
    }
    let free = defs.iter().any(|d| d.owner.is_none());
    // A type alias can hide the associated item even when a free function exists.
    let unresolved_owner =
        matches!(form,Form::Path(Some(o)) if o.chars().next().is_some_and(char::is_uppercase));
    let indices: Vec<_> = defs
        .iter()
        .enumerate()
        .filter(|(_, d)| match form {
            Form::Method(_) => d.receiver,
            Form::GenericMember => d.owner.is_some(),
            Form::Implementation(_) => false,
            Form::Path(_) => d.owner.is_none() || !free || unresolved_owner,
        })
        .map(|(i, _)| i)
        .collect();
    let uncertain = indices.len() > 1
        || matches!(form, Form::Method(_))
        || matches!(form, Form::Path(_)) && !free;
    (indices, uncertain)
}

fn same_trait(d: &Definition, usage: &Usage) -> bool {
    d.trait_member && d.origin.is_some() && d.origin == usage.origin
}
pub(super) fn implementation(defs: &[&Definition], usage: &Usage) -> bool {
    matches!(usage.form, Form::Implementation(_)) && defs.iter().any(|d| same_trait(d, usage))
}

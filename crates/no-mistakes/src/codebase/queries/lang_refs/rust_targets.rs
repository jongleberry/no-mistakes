use crate::codebase::lang_frontends::rust_members::items::{Definition, Form, Usage};

pub(super) fn targets(
    defs: &[&Definition],
    usage: &Usage,
    aliases: impl Fn(&str, &str) -> bool,
) -> (Vec<usize>, bool) {
    let form = &usage.form;
    let owner = match form {
        Form::Implementation(o) => Some(o),
        Form::Qualified(o) | Form::Method(o) | Form::Path(o) => o.as_ref(),
    };
    let exact: Vec<_> = defs
        .iter()
        .enumerate()
        .filter(|(_, d)| {
            let candidate = match form {
                Form::Qualified(_) => d.owner.as_ref(),
                Form::Implementation(_) if !d.trait_member => return false,
                Form::Method(_) if !d.receiver => return false,
                _ => d.owner.as_ref().or(d.module.as_ref()),
            };
            if matches!(form, Form::Qualified(_) | Form::Implementation(_))
                && d.owner.is_some()
                && same_origin(d, usage)
            {
                return true;
            }
            candidate.is_some_and(|o| owner.is_some_and(|n| n == o || aliases(o, n)))
        })
        .map(|(i, _)| i)
        .collect();
    let namesake = !exact.is_empty();
    // A foreign receiver can implement a local trait. An impl names its
    // trait directly, so preserve its spelling match when origins are known.
    if namesake
        && (defs.len() == 1
            || exact.iter().any(|&i| same_origin(defs[i], usage))
            || (matches!(form, Form::Implementation(_))
                && usage.origin.is_some()
                && defs.iter().all(|d| !d.trait_member || d.origin.is_some())))
    {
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
            Form::Qualified(_) => d.owner.is_some(),
            Form::Implementation(_) => {
                d.trait_member && (usage.origin.is_none() || d.origin.is_none())
            }
            Form::Path(_) => {
                if namesake {
                    d.owner.is_some() || d.module.is_some()
                } else {
                    d.owner.is_none() || !free || unresolved_owner
                }
            }
        })
        .map(|(i, _)| i)
        .collect();
    let uncertain = namesake
        || indices.len() > 1
        || matches!(form, Form::Method(_))
        || matches!(form, Form::Path(_)) && !free;
    (indices, uncertain)
}

fn same_origin(d: &Definition, usage: &Usage) -> bool {
    d.origin.is_some() && d.origin == usage.origin
}
pub(super) fn implementation(defs: &[&Definition], usage: &Usage) -> bool {
    matches!(usage.form, Form::Implementation(_))
        && (usage.origin.is_none() || defs.iter().any(|d| d.trait_member && same_origin(d, usage)))
}

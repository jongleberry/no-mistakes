//! Only an unambiguous identity conversion counts a file. Unknown conversions
//! remain possible, even when the caller omits the static class.
use super::super::types::ArgumentValue;
use super::{
    accessible_from, BTreeSet, Bindings, CSharpCallKind, CSharpCallableDecl, CSharpInvocation,
    DotnetFactMap, Index, Path, PathBuf,
};

#[derive(Default)]
pub(crate) struct Usage {
    pub files: BTreeSet<PathBuf>,
    pub possible: bool,
}

pub(crate) fn extension_usage(
    facts: &DotnetFactMap,
    target: &Path,
    names: &[String],
) -> std::collections::BTreeMap<String, Usage> {
    let mut usage = std::collections::BTreeMap::<String, Usage>::new();
    let wanted: BTreeSet<_> = names.iter().map(String::as_str).collect();
    let methods: BTreeSet<_> = facts.files[target]
        .invocations
        .decls
        .iter()
        .filter(|d| {
            d.shape.extension
                && (wanted.contains(d.name.as_str())
                    || d.owner_type
                        .as_deref()
                        .is_some_and(|owner| wanted.contains(owner)))
        })
        .map(|d| d.name.as_str())
        .collect();
    if methods.is_empty() {
        return usage;
    }
    let index = Index::new(facts, |name| methods.contains(name));
    let mut by_name = std::collections::BTreeMap::<_, Vec<_>>::new();
    for owner in facts.files.values() {
        for d in &owner.invocations.decls {
            if d.shape.extension && methods.contains(d.name.as_str()) {
                by_name.entry(&d.name).or_default().push((owner, d));
            }
        }
    }
    for source in facts
        .files
        .values()
        .filter(|f| f.path != target)
        .flat_map(|file| file.contexts(facts))
    {
        let file = source.file;
        let bindings = Bindings::new(&file.invocations);
        let scope = std::cell::OnceCell::new();
        for call in &file.invocations.invocations {
            let CSharpCallKind::Member { member, .. } = &call.kind else {
                continue;
            };
            let Some(candidates) = by_name.get(member) else {
                continue;
            };
            let allowed = scope.get_or_init(|| source.scope(facts));
            let receiver = bindings.known_receiver(call);
            if index.instance_wins(facts, source, call, &bindings, allowed) {
                continue;
            }
            let mut count = 0;
            let mut matches = Vec::new();
            for &(owner, d) in candidates {
                let Some(unconditional_import) = index.visible(facts, source, d, call) else {
                    continue;
                };
                if !d.shape.fits(call.arguments.len())
                    || (call.type_arity != 0 && call.type_arity != d.type_arity)
                    || !allowed.iter().any(|p| {
                        facts
                            .projects
                            .get(p)
                            .is_some_and(|project| project.compile_files.contains(&owner.path))
                    })
                {
                    continue;
                }
                let access = accessible_from(source.owns(facts, owner), d, call);
                if access == Some(false) {
                    continue;
                }
                let Some(identity) = compatible(receiver, call, d) else {
                    continue;
                };
                count += 1;
                if owner.path == target {
                    let exact = identity
                        && unconditional_import
                        && access == Some(true)
                        && !d.conditional
                        && !call.conditional
                        && !call.in_error_node;
                    matches.push((d, exact));
                }
            }
            for (d, exact) in matches {
                for name in std::iter::once(&d.name).chain(&d.owner_type) {
                    let row = usage.entry(name.clone()).or_default();
                    if count == 1 && exact {
                        row.files.insert(file.path.clone());
                    } else {
                        row.possible = true;
                    }
                }
            }
        }
    }
    usage
}

fn compatible(
    receiver: Option<&str>,
    call: &CSharpInvocation,
    d: &CSharpCallableDecl,
) -> Option<bool> {
    let Some((first, rest)) = d.parameters.split_first() else {
        return Some(false);
    };
    let mut exact = identity(receiver, &first.ty)?
        && d.type_arity == 0
        && first.mode.is_none()
        && rest.len() == call.arguments.len();
    for (i, arg) in call.arguments.iter().enumerate() {
        let param = match &arg.name {
            Some(name) => rest.iter().find(|p| &p.name == name),
            None => rest.get(i),
        };
        let Some(param) = param else {
            return Some(false);
        };
        let ArgumentValue::Exact(ty) = arg.value else {
            exact = false;
            continue;
        };
        exact &= argument_compatible(ty, &param.ty, param.mode, arg.mode)?;
    }
    Some(exact)
}

fn argument_compatible(
    actual: &str,
    expected: &str,
    param_mode: Option<&str>,
    arg_mode: Option<&str>,
) -> Option<bool> {
    if actual == "char"
        && expected == "int"
        && arg_mode.is_none()
        && matches!(param_mode, None | Some("in"))
    {
        return Some(false);
    }
    Some(identity(Some(actual), expected)? && param_mode == arg_mode)
}

fn identity(actual: Option<&str>, expected: &str) -> Option<bool> {
    let primitive = |ty: &str| matches!(ty, "string" | "int" | "bool" | "char");
    match actual {
        Some(ty) if primitive(ty) && primitive(expected) => (ty == expected).then_some(true),
        _ => Some(false),
    }
}

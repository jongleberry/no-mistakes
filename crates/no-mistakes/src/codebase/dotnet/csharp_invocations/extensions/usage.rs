//! Only an unambiguous identity conversion counts a file. Unknown conversions
//! remain possible, even when the caller omits the static class.
use super::super::types::ArgumentValue;
use super::{
    accessible_from, dotnet_file_scope, BTreeSet, Bindings, CSharpCallKind, CSharpCallableDecl,
    CSharpInvocation, DotnetFactMap, Index, Path, PathBuf,
};

#[derive(Default)]
pub(crate) struct Usage {
    pub files: BTreeSet<PathBuf>,
    pub possible: bool,
}

pub(crate) fn extension_usage(facts: &DotnetFactMap, target: &Path, name: &str) -> Usage {
    let mut usage = Usage::default();
    let methods: BTreeSet<_> = facts.files[target]
        .invocations
        .decls
        .iter()
        .filter(|d| d.shape.extension && matches_name(d, name))
        .map(|d| d.name.as_str())
        .collect();
    for method in methods {
        let index = Index::new(facts, method);
        let candidates: Vec<_> = facts
            .files
            .values()
            .flat_map(|owner| {
                owner
                    .invocations
                    .decls
                    .iter()
                    .filter(|d| d.name == method && d.shape.extension)
                    .map(move |d| (owner, d))
            })
            .collect();
        for file in facts.files.values().filter(|f| f.path != target) {
            let bindings = Bindings::new(&file.invocations);
            let scope = std::cell::OnceCell::new();
            for call in &file.invocations.invocations {
                if !matches!(&call.kind, CSharpCallKind::Member {member,..} if member == method) {
                    continue;
                }
                let allowed = scope.get_or_init(|| dotnet_file_scope(facts, file));
                let receiver = bindings.known_receiver(call);
                if index.instance_wins(facts, file, call, &bindings, allowed) {
                    continue;
                }
                let mut count = 0;
                let mut found = false;
                let mut exact = false;
                for &(owner, d) in &candidates {
                    if !d.shape.fits(call.arguments.len())
                        || (call.type_arity != 0 && call.type_arity != d.type_arity)
                        || !index.visible(facts, file, d.namespace.as_deref(), call)
                        || !allowed.iter().any(|p| {
                            facts
                                .projects
                                .get(p)
                                .is_some_and(|project| project.compile_files.contains(&owner.path))
                        })
                    {
                        continue;
                    }
                    let access = accessible_from(owner.project == file.project, d, call);
                    if access == Some(false) {
                        continue;
                    }
                    let Some(identity) = compatible(receiver, call, d) else {
                        continue;
                    };
                    count += 1;
                    if owner.path == target && matches_name(d, name) {
                        found = true;
                        exact = identity
                            && access == Some(true)
                            && !d.conditional
                            && !call.conditional
                            && !call.in_error_node;
                    }
                }
                if found && count == 1 && exact {
                    usage.files.insert(file.path.clone());
                    break;
                }
                usage.possible |= found;
            }
        }
    }
    usage
}

fn matches_name(d: &CSharpCallableDecl, name: &str) -> bool {
    d.name == name || d.owner_type.as_deref() == Some(name)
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
        exact &= identity(Some(ty), &param.ty)? && param.mode == arg.mode;
    }
    Some(exact)
}

fn identity(actual: Option<&str>, expected: &str) -> Option<bool> {
    let primitive = |ty: &str| matches!(ty, "string" | "int" | "bool" | "char");
    match actual {
        Some(ty) if primitive(ty) && primitive(expected) => (ty == expected).then_some(true),
        _ => Some(false),
    }
}

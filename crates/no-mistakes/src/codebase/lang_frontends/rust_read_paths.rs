use super::RustMembers;
use crate::codebase::dependencies::graph::rust_test_facts::ExternalPaths;
use crate::fx::FxHashSet;

/// Read what the paths of one file say: the names after `::` on a path that
/// starts in a dependency, and what each name is written after.
pub(super) fn read_paths(
    members: &mut RustMembers,
    paths: &FxHashSet<String>,
    type_paths: &FxHashSet<String>,
    external: &ExternalPaths,
    dependencies: &FxHashSet<String>,
) {
    let has_deps = !dependencies.is_empty();
    if paths.is_empty() && type_paths.is_empty() && !has_deps {
        return;
    }
    let Some(bindings) = external.top_bindings() else {
        return;
    };
    let mut raw: Vec<&str> = Vec::new();
    let mut exp: Vec<&str> = Vec::new();
    let mut next: Vec<&str> = Vec::new();
    for path in paths.iter().chain(type_paths) {
        raw.clear();
        raw.extend(path.split('.'));
        record(
            members,
            &raw,
            false,
            &bindings,
            dependencies,
            (&mut exp, &mut next),
        );
    }
    // A `use` is not among the dotted paths, so take those too when the crate
    // has local dependencies. Only its last segment is the imported name.
    if has_deps {
        for (segments, import) in &external.paths {
            if !import {
                continue;
            }
            raw.clear();
            raw.extend(segments.iter().map(String::as_str));
            record(
                members,
                &raw,
                true,
                &bindings,
                dependencies,
                (&mut exp, &mut next),
            );
        }
    }
    members.written_after.sort_unstable();
    members.written_after.dedup();
    if has_deps {
        members.dependency_names.sort_unstable();
        members.dependency_names.dedup();
        members.local_names.sort_unstable();
        members.local_names.dedup();
    }
}

fn record<'a>(
    members: &mut RustMembers,
    raw: &[&'a str],
    import: bool,
    bindings: &crate::fx::FxHashMap<&str, &'a [String]>,
    dependencies: &FxHashSet<String>,
    (exp, next): (&mut Vec<&'a str>, &mut Vec<&'a str>),
) {
    let Some(&head) = raw.first() else {
        return;
    };
    let expanded: &[&'a str] = if !is_relative(head) && bindings.contains_key(head) {
        exp.clear();
        exp.extend_from_slice(raw);
        for _ in 0..4 {
            let Some(&first) = exp.first() else {
                break;
            };
            if is_relative(first) {
                break;
            }
            let Some(target) = bindings.get(first) else {
                break;
            };
            next.clear();
            next.extend(target.iter().map(String::as_str));
            next.extend_from_slice(&exp[1..]);
            std::mem::swap(exp, next);
        }
        exp.as_slice()
    } else {
        raw
    };
    if !import {
        for pair in expanded.windows(2) {
            if !is_relative(pair[0]) {
                members
                    .written_after
                    .push((pair[1].to_owned(), pair[0].to_owned()));
            }
        }
    }
    if dependencies.is_empty() {
        return;
    }
    if expanded
        .first()
        .is_some_and(|first| dependencies.contains(*first))
    {
        let first = if import {
            raw.len().saturating_sub(1)
        } else {
            1
        };
        for &name in raw.iter().skip(first.max(1)) {
            members.dependency_names.push(name.to_owned());
        }
    } else if raw.len() > 1 {
        if let Some(&last) = raw.last() {
            members.local_names.push(last.to_owned());
        }
    }
}

fn is_relative(head: &str) -> bool {
    matches!(head, "crate" | "self" | "super")
}

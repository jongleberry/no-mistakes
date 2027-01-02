use super::targets::target_for_node;
use super::{libtest, Modules, TargetWalkOut, TargetWalkSeed};
use crate::fx::fx_set;
use std::collections::VecDeque;

pub(super) fn walk_target(
    out: &mut TargetWalkOut<'_>,
    seed: TargetWalkSeed<'_>,
    modules: &Modules<'_>,
) {
    let mut filters = libtest::Filters::default();
    let mut visited = fx_set();
    // Integration tests, and bench or example targets with `test = true`, are
    // compiled as tests themselves. Their helpers share that uncertainty.
    let test_build = matches!(seed.flag, "--test" | "--bench" | "--example");
    let mut queue = VecDeque::from([(
        seed.entry,
        Vec::<String>::new(),
        false,
        test_build,
        vec![seed.entry],
        Vec::<String>::new(),
    )]);
    while let Some((file, segs, in_test_mod, test_build, ancestors, gates)) = queue.pop_front() {
        if !visited.insert((file, segs.clone(), in_test_mod, test_build, gates.clone())) {
            continue;
        }
        let parsed = modules.inventory.get(file).map(|(_, p)| *p);
        filters.observe(&segs, parsed);
        let child_links = modules.child_file_links(file);
        let include_links = modules.includes_for_file(file);
        let has_children = !child_links.is_empty() || !include_links.is_empty();
        if test_build && parsed.is_none() {
            out.unparsed_test_readers.insert(file.to_path_buf());
        }
        if let Some(target) = target_for_node(&seed, file, &segs, in_test_mod, parsed) {
            if target.module_path.is_none()
                && seed.flag == "--test"
                && file == seed.entry
                && has_children
                && parsed.is_some_and(|p| !p.has_test_functions && p.inline.is_empty())
            {
                out.harness_containers.insert(file.to_path_buf());
            }
            filters.push(file, target, parsed, &segs, gates.clone());
        }
        for (inline_scope, mod_name, child, test_only, features) in child_links {
            if ancestors.contains(child) {
                continue;
            }
            let child_test = in_test_mod || *test_only;
            let mut next_segs = segs.clone();
            next_segs.extend(inline_scope.iter().cloned());
            next_segs.push((*mod_name).to_string());
            let mut next_ancestors = ancestors.clone();
            next_ancestors.push(*child);
            let mut next_gates = gates.clone();
            next_gates.extend_from_slice(features);
            queue.push_back((
                *child,
                next_segs,
                child_test,
                test_build || child_test,
                next_ancestors,
                next_gates,
            ));
        }
        for (scope, child, test_only, expr_position) in include_links {
            let child = *child;
            if ancestors.contains(&child) {
                continue;
            }
            let mut next_ancestors = ancestors.clone();
            next_ancestors.push(child);
            let mut next_segs = segs.clone();
            next_segs.extend(scope.iter().cloned());
            let include_test_build = !*expr_position && (test_build || in_test_mod || *test_only);
            queue.push_back((
                child,
                next_segs,
                in_test_mod && !*expr_position,
                include_test_build,
                next_ancestors,
                gates.clone(),
            ));
        }
    }
    filters.finish(out, seed.meta);
}

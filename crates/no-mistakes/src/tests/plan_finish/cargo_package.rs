use super::GroupedExecutionTarget;
use std::collections::BTreeSet;

pub(super) fn absorb_named_targets(groups: &mut [GroupedExecutionTarget]) {
    // Only a selected package command subsumes its named siblings. Keep
    // selectors when a scope filter removed the conditional target.
    let packages: BTreeSet<_> = groups
        .iter()
        .filter(|g| g.runner == "cargo" && g.runner_args.len() == 4)
        .map(|g| (g.base_command.clone(), g.runner_args.clone()))
        .collect();
    for group in groups.iter_mut().filter(|g| g.runner == "cargo") {
        let args = &mut group.runner_args;
        if !packages.is_empty()
            && args.len() > 4
            && args[0] == "--manifest-path"
            && args[2] == "-p"
            && matches!(
                args[4].as_str(),
                "--lib" | "--bin" | "--test" | "--example" | "--bench"
            )
            && packages.contains(&(group.base_command.clone(), args[..4].to_vec()))
        {
            args.truncate(4);
        }
    }
}

use crate::tests::TestPlan;
use std::cmp::Ordering;
use std::hash::{Hash, Hasher};

#[derive(Clone, Copy)]
struct CommandParts<'a> {
    cwd: Option<&'a str>,
    base: &'a [String],
    args: &'a [String],
}

impl<'a> CommandParts<'a> {
    fn tokens(self) -> impl Iterator<Item = &'a String> {
        self.base.iter().chain(self.args)
    }
}

impl PartialEq for CommandParts<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.cwd == other.cwd && self.tokens().eq(other.tokens())
    }
}
impl Eq for CommandParts<'_> {}

impl Hash for CommandParts<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.cwd.hash(state);
        for token in self.tokens() {
            token.hash(state);
        }
    }
}

impl PartialOrd for CommandParts<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for CommandParts<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.cwd
            .cmp(&other.cwd)
            .then_with(|| self.tokens().cmp(other.tokens()))
    }
}

fn visit_command_parts<'a>(plan: &'a TestPlan, mut visit: impl FnMut(CommandParts<'a>) -> bool) {
    let mut merged_cargo = false;
    // Cargo has already merged module filters. Native runners use the grouped
    // rows below so a full suite subsumes its individual class filters.
    for target in plan
        .execution_targets
        .iter()
        .filter(|target| target.runner == "cargo")
    {
        merged_cargo = true;
        if !visit(CommandParts {
            cwd: target.cwd.as_deref(),
            base: &target.base_command,
            args: &target.runner_args,
        }) {
            return;
        }
    }
    for row in plan.execution_rows() {
        if merged_cargo && row.target.runner == "cargo" {
            continue;
        }
        if !visit(CommandParts {
            cwd: row.cwd,
            base: row.target.base_command,
            args: row.target.runner_args,
        }) {
            return;
        }
    }
}

pub fn commands_for_plan(plan: &TestPlan) -> Vec<String> {
    let mut commands = Vec::new();
    visit_command_parts(plan, |parts| {
        commands.push(no_mistakes_impacted_checks::render::in_directory(
            parts.cwd,
            super::shell_join_iter(parts.tokens()),
        ));
        true
    });
    commands.sort();
    commands.dedup();
    commands
}

fn command_parts_units(parts: CommandParts<'_>) -> usize {
    let separators = (parts.base.len() + parts.args.len()).saturating_sub(1);
    let tokens = parts.tokens().fold(0usize, |total, token| {
        total.saturating_add(super::shell_quote_units(token))
    });
    // The ./ prefix is shell-safe and the wrapper is ASCII.
    let wrapper = parts
        .cwd
        .map_or(0, |dir| "(cd ./ && )".len() + super::shell_quote_units(dir));
    wrapper
        .saturating_add(separators)
        .saturating_add(tokens)
        .saturating_add(1)
}

fn command_list_size_until(plan: &TestPlan, limit: usize) -> usize {
    let mut unique = crate::fx::FxHashSet::default();
    let mut units = 0usize;
    visit_command_parts(plan, |parts| {
        if unique.insert(parts) {
            units = units.saturating_add(command_parts_units(parts));
            return units <= limit;
        }
        true
    });
    units
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
pub fn command_list_size(plan: &TestPlan) -> usize {
    command_list_size_until(plan, usize::MAX)
}

pub fn command_list_size_exceeds(plan: &TestPlan, limit: usize) -> bool {
    command_list_size_until(plan, limit) > limit
}

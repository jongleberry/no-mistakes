use crate::tests::TestPlan;
use std::cmp::Ordering;
use std::hash::{Hash, Hasher};

#[derive(Clone, Copy)]
struct CommandParts<'a> {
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
        self.tokens().eq(other.tokens())
    }
}
impl Eq for CommandParts<'_> {}

impl Hash for CommandParts<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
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
        self.tokens().cmp(other.tokens())
    }
}

fn visit_command_parts<'a>(plan: &'a TestPlan, mut visit: impl FnMut(CommandParts<'a>)) {
    let mut merged_cargo = false;
    // Cargo has already merged module filters. Native runners use the grouped
    // rows below so a full suite subsumes its individual class filters.
    for target in plan
        .execution_targets
        .iter()
        .filter(|target| target.runner == "cargo")
    {
        merged_cargo = true;
        visit(CommandParts {
            base: &target.base_command,
            args: &target.runner_args,
        });
    }
    for row in plan.execution_rows() {
        if merged_cargo && row.target.runner == "cargo" {
            continue;
        }
        visit(CommandParts {
            base: row.target.base_command,
            args: row.target.runner_args,
        });
    }
}

pub fn commands_for_plan(plan: &TestPlan) -> Vec<String> {
    let mut commands = Vec::new();
    visit_command_parts(plan, |parts| {
        commands.push(super::shell_join_iter(parts.tokens()));
    });
    commands.sort();
    commands.dedup();
    commands
}

pub fn command_list_size(plan: &TestPlan) -> usize {
    let mut unique = crate::fx::FxHashSet::default();
    let mut units = 0usize;
    visit_command_parts(plan, |parts| {
        if unique.insert(parts) {
            let separators = (parts.base.len() + parts.args.len()).saturating_sub(1);
            let tokens = parts.tokens().fold(0usize, |total, token| {
                total.saturating_add(super::shell_quote_units(token))
            });
            units = units.saturating_add(separators.saturating_add(tokens).saturating_add(1));
        }
    });
    units
}

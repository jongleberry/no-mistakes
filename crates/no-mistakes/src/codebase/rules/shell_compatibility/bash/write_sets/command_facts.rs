use super::super::condition::ArithmeticValues;
use super::{Boundary, Command};
use crate::fx::FxHashSet;

pub(super) fn collect(commands: &[Command<'_>]) -> (FxHashSet<String>, ArithmeticValues) {
    let mut dependencies = ArithmeticValues::default();
    let mut scopes = Vec::new();
    let mut isolated_depth = 0;
    let mut names = FxHashSet::default();
    for command in commands {
        if command.boundary != Boundary::CasePattern {
            dependencies.record_command(&command.words);
        }
        match command.boundary {
            Boundary::Open {
                function,
                isolated,
                enters_function,
                ..
            } => {
                if isolated_depth == 0 {
                    if let Some((name, true)) = function {
                        names.insert(name.to_owned());
                    }
                }
                let scoped = isolated || enters_function;
                scopes.push(scoped);
                isolated_depth += usize::from(scoped);
            }
            Boundary::Close { .. } => {
                isolated_depth -= usize::from(scopes.pop().unwrap_or(false));
            }
            _ => {}
        }
    }
    (names, dependencies)
}

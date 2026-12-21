use super::super::condition::ArithmeticValues;
use super::{Boundary, Command};
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Default)]
pub(super) struct ScopedFunctions {
    scopes: FxHashMap<usize, FunctionScope>,
}

struct FunctionScope {
    parent: Option<usize>,
    names: FxHashSet<String>,
}

impl ScopedFunctions {
    pub(super) fn contains(&self, function: usize, name: &str) -> bool {
        let mut parent = self.scopes.get(&function).and_then(|scope| scope.parent);
        while let Some(scope) = parent.and_then(|index| self.scopes.get(&index)) {
            if scope.names.contains(name) {
                return true;
            }
            parent = scope.parent;
        }
        false
    }
}

pub(super) fn collect(
    commands: &[Command<'_>],
) -> (FxHashSet<String>, ScopedFunctions, ArithmeticValues) {
    let mut dependencies = ArithmeticValues::default();
    let mut scopes = Vec::new();
    let mut functions = ScopedFunctions::default();
    let mut parent = None;
    let mut names = FxHashSet::default();
    for (index, command) in commands.iter().enumerate() {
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
                if let Some((name, _)) = function {
                    let visible = parent
                        .and_then(|index| functions.scopes.get_mut(&index))
                        .map_or(&mut names, |scope| &mut scope.names);
                    visible.insert(name.to_owned());
                }
                scopes.push(parent);
                if isolated || enters_function {
                    functions.scopes.insert(
                        index,
                        FunctionScope {
                            parent,
                            names: FxHashSet::default(),
                        },
                    );
                    parent = Some(index);
                }
            }
            Boundary::Close { .. } => {
                parent = scopes.pop().flatten();
            }
            _ => {}
        }
    }
    (names, functions, dependencies)
}

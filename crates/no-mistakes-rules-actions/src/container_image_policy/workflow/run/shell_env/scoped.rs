//! Restore bindings when leaving a subshell or a function-local declaration.

use super::{copy_binding, Assignment, FxHashMap};

type Env = FxHashMap<String, String>;

#[derive(Default)]
pub(super) struct Bindings(Vec<Saved>);

struct Saved {
    end: usize,
    name: String,
    shell: Env,
    child: Env,
}

impl Bindings {
    pub(super) fn enter(&mut self, assignment: &Assignment, shell: &mut Env, child: &mut Env) {
        self.expire(assignment.offset, shell, child);
        if let Some(end) = assignment.local_until {
            self.save(&assignment.name, end, shell, child);
        }
    }

    pub(super) fn save(&mut self, name: &str, end: usize, shell: &Env, child: &Env) {
        let mut saved = Saved {
            end,
            name: name.to_owned(),
            shell: Env::default(),
            child: Env::default(),
        };
        copy_binding(shell, &mut saved.shell, &saved.name);
        copy_binding(child, &mut saved.child, &saved.name);
        self.0.push(saved);
    }

    pub(super) fn expire(&mut self, offset: usize, shell: &mut Env, child: &mut Env) {
        while let Some(saved) = self.0.pop_if(|saved| saved.end < offset) {
            copy_binding(&saved.shell, shell, &saved.name);
            copy_binding(&saved.child, child, &saved.name);
        }
    }
}

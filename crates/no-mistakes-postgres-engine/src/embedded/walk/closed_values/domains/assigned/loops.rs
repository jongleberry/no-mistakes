#[derive(Default)]
pub(super) struct Loops {
    pub(super) current: Option<usize>,
    // Parent loop, source start and first scope created inside the loop.
    entries: Vec<(Option<usize>, u32, usize)>,
}

impl Loops {
    pub(super) fn enter(&mut self, start: u32, first_scope: usize) {
        self.entries.push((self.current, start, first_scope));
        self.current = Some(self.entries.len() - 1);
    }

    pub(super) fn leave(&mut self) {
        self.current = self.current.and_then(|id| self.entries[id].0);
    }

    pub(super) fn start(&self, mut enclosing: Option<usize>, mut end: u32, owner: usize) -> u32 {
        while let Some(id) = enclosing {
            let (parent, start, first_scope) = self.entries[id];
            if owner >= first_scope {
                break;
            }
            end = start;
            enclosing = parent;
        }
        end
    }
}

// Roll back only the first arm's insertions, then union them after the second.
#[derive(Default)]
struct ChunkInvalidations {
    origins: FxHashSet<u32>,
    additions: Vec<u32>,
}

impl ChunkInvalidations {
    fn extend(&mut self, origins: impl IntoIterator<Item = u32>) {
        for origin in origins {
            if self.origins.insert(origin) {
                self.additions.push(origin);
            }
        }
    }

    fn rollback(&mut self, start: usize) -> Vec<u32> {
        let added = self.additions.split_off(start);
        for origin in &added {
            self.origins.remove(origin);
        }
        added
    }
}

impl<'a> ChunkCalls<'_, 'a> {
    fn alternatives(&mut self, left: impl FnOnce(&mut Self), right: impl FnOnce(&mut Self)) {
        let start = self.invalidated.additions.len();
        left(self);
        let added = self.invalidated.rollback(start);
        right(self);
        self.invalidated.extend(added);
    }
}

use super::{BatchPaths, Binding, Request};
use crate::flow_index::{ITEMS, KEYS};

impl BatchPaths {
    pub fn no_leftovers(&mut self, source: &Request) {
        for path in &mut self.live {
            if let Some(Some(Binding::Subset(call, field))) = path.value(source) {
                if path.send == Some(call) {
                    path.no_leftovers.insert(call);
                    path.absent_leftovers |= field;
                }
            }
        }
    }

    pub fn no_leftovers_field(&mut self, source: &Request, field: u8) {
        for path in &mut self.live {
            if let Some(Some(Binding::Call(call))) = path.value(source) {
                if path.send == Some(call) && !path.stripped.contains(&call) {
                    path.absent_leftovers |= field;
                }
            }
        }
    }
    pub fn observe_leftovers(&mut self, call: usize) {
        for path in &mut self.live {
            path.observed_leftovers |= path.send == Some(call) && !path.stripped.contains(&call);
        }
    }

    pub fn observed_leftovers(&self) -> impl Iterator<Item = (usize, u8)> + '_ {
        self.live.iter().filter_map(|path| {
            let call = path.send?;
            // Only absence of the operation's own subset can clear a bare return.
            let possibly_lost = (ITEMS | KEYS) & !path.absent_leftovers;
            path.observed_leftovers.then_some((call, possibly_lost))
        })
    }

    pub fn strip(&mut self, call: usize) {
        for path in &mut self.live {
            path.stripped.insert(call);
        }
    }

    pub fn drops_leftovers(&self, call: usize) -> bool {
        self.live
            .iter()
            .chain(&self.continuing)
            .any(|path| path.stripped.contains(&call) && !path.no_leftovers.contains(&call))
    }

    pub fn stripped_calls(&self) -> impl Iterator<Item = usize> + '_ {
        self.live
            .iter()
            .flat_map(|path| path.stripped.difference(&path.no_leftovers).copied())
    }

    pub fn may_be_stripped(&self, call: usize) -> bool {
        self.live.iter().any(|path| path.stripped.contains(&call))
    }
}

use super::{BatchPaths, Binding, Request};

impl BatchPaths {
    pub fn no_leftovers(&mut self, source: &Request) {
        for path in &mut self.live {
            if let Some(Some(Binding::Subset(call))) = path.value(source) {
                if path.send == Some(call) {
                    path.no_leftovers.insert(call);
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
}

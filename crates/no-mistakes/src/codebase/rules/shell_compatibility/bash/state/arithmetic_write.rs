use super::State;

impl State {
    pub fn apply_arithmetic_write(&mut self, name: Option<&str>, mut invalidate: impl FnMut(&str)) {
        if let Some(name) = name {
            self.mark_arith_write(name);
            invalidate(name);
            return;
        }
        self.record_dynamic_scalar();
        let names: Vec<_> = self.arrays.keys().cloned().collect();
        for name in names {
            self.mark_arith_write(&name);
            invalidate(&name);
        }
    }
}

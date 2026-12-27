use super::{Body, Expr, Ranged};

impl<'ast> Body<'ast> {
    // Only a simple local binding can keep a generator private until a
    // later read. Other contexts can hand it to code that iterates it.
    pub(super) fn assignment(&mut self, targets: &[Expr], value: &'ast Expr) {
        let mut local = true;
        for target in targets {
            if let Expr::Name(name) = target {
                local &= !self.shared.contains(name.id.as_str());
                self.aliases
                    .entry(name.id.to_string())
                    .or_default()
                    .push(value);
            } else {
                local = false;
            }
        }
        if local {
            self.lazy.insert(value.start());
        } else {
            self.read(value);
        }
    }
}

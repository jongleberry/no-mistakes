impl Cases {
    fn rebind(&mut self, target: &Expr) {
        match target {
            Expr::Name(name) => self.shadow(name.id.as_str()),
            Expr::Tuple(tuple) => tuple.elts.iter().for_each(|item| self.rebind(item)),
            Expr::List(list) => list.elts.iter().for_each(|item| self.rebind(item)),
            Expr::Starred(star) => self.rebind(&star.value),
            _ => {}
        }
    }

    fn unknown_base(&self, base: &Expr) -> bool {
        match base {
            Expr::Name(name) => {
                self.uncertain.contains(name.id.as_str()) || name.id.contains("Test")
            }
            Expr::Attribute(attr) => attr.attr.contains("Test") || self.unknown_base(&attr.value),
            Expr::Subscript(sub) => self.unknown_base(&sub.value),
            _ => true,
        }
    }
}

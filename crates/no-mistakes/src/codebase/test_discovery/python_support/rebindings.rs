impl Cases {
    fn rebindings(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Assign(assign) => {
                for target in &assign.targets {
                    self.rebind(target);
                }
            }
            Stmt::AnnAssign(assign) if assign.value.is_some() => self.rebind(&assign.target),
            Stmt::FunctionDef(function) => self.shadow(function.name.as_str()),
            Stmt::For(loop_) => self.rebind(&loop_.target),
            Stmt::AugAssign(assign) => self.rebind(&assign.target),
            Stmt::With(with) => {
                for item in &with.items {
                    if let Some(target) = &item.optional_vars {
                        self.rebind(target);
                    }
                }
            }
            Stmt::Try(block) => {
                for handler in &block.handlers {
                    let ruff_python_ast::ExceptHandler::ExceptHandler(handler) = handler;
                    if let Some(name) = &handler.name {
                        self.shadow(name.as_str());
                    }
                }
            }
            _ => {}
        }
    }

    fn rebind(&mut self, target: &Expr) {
        match target {
            Expr::Name(name) => {
                let name = name.id.as_str();
                self.shadow(name);
                self.uncertain.insert(name.to_owned());
            }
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

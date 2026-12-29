impl Reader<'_> {
    fn constructor_value(&self, expr: &Expr) -> Option<String> {
        match expr {
            Expr::Call(call) => self.constructor_type(call),
            _ => None,
        }
    }

    fn constructor_type(&self, call: &ruff_python_ast::ExprCall) -> Option<String> {
        let raw = dotted(&call.func)?;
        match call.func.as_ref() {
            Expr::Name(name) => self.constructor_name(name.id.as_str(), raw),
            Expr::Attribute(_) if self.constructor_root_stable(&call.func) => Some(raw),
            _ => None,
        }
    }

    fn constructor_name(&self, name: &str, raw: String) -> Option<String> {
        let writes = self.writes(name)?;
        let mut imported = false;
        let mut class = None;
        for write in writes {
            match &write.constructor {
                ConstructorWrite::Import => imported = true,
                ConstructorWrite::Class(path) => {
                    if class.is_some_and(|known| known != path) {
                        return None;
                    }
                    class = Some(path);
                }
                ConstructorWrite::Invalid => return None,
            }
        }
        match (imported, class) {
            (false, Some(path)) => Some(path.clone()),
            (true, None) => Some(raw),
            _ => None,
        }
    }

    fn constructor_root_stable(&self, expr: &Expr) -> bool {
        let mut root = expr;
        while let Expr::Attribute(attr) = root {
            root = &attr.value;
        }
        let Expr::Name(name) = root else {
            return false;
        };
        let Some(writes) = self.writes(name.id.as_str()) else {
            return true;
        };
        let mut imported = false;
        let mut class = false;
        for write in writes {
            match &write.constructor {
                ConstructorWrite::Import => imported = true,
                ConstructorWrite::Class(_) => class = true,
                ConstructorWrite::Invalid => return false,
            }
        }
        !(imported && class)
    }
}

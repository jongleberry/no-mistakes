impl Reader<'_> {
    fn constructor_value(&self, expr: &Expr) -> Option<PythonTypeRef> {
        match expr {
            Expr::Call(call) => self.constructor_type(call),
            _ => None,
        }
    }

    fn constructor_type(&self, call: &ruff_python_ast::ExprCall) -> Option<PythonTypeRef> {
        let raw = dotted(&call.func)?;
        match call.func.as_ref() {
            Expr::Name(name) => self.constructor_name(name.id.as_str()),
            Expr::Attribute(_) => self.qualified_type_in_scope(&raw),
            _ => None,
        }
    }

    fn constructor_name(&self, name: &str) -> Option<PythonTypeRef> {
        let writes = self.writes(name)?;
        let mut imported = BTreeSet::new();
        let mut classes = BTreeSet::new();
        for write in writes {
            match &write.constructor {
                PythonBinding::Import(target) => {
                    imported.insert(target.clone());
                }
                PythonBinding::Class(path) => {
                    classes.insert(path.clone());
                }
                PythonBinding::Invalid => return None,
            }
        }
        if imported.len() == 1 && classes.is_empty() {
            return imported.into_iter().next().map(PythonTypeRef::Module);
        }
        if classes.len() == 1 && imported.is_empty() {
            return classes.into_iter().next().map(PythonTypeRef::Local);
        }
        None
    }

    fn type_in_scope(&self, raw: &str) -> Option<PythonTypeRef> {
        if raw.contains('.') {
            return self.qualified_type_in_scope(raw);
        }
        let writes = self.writes(raw)?;
        let mut imported = BTreeSet::new();
        let mut classes = BTreeSet::new();
        for write in writes {
            match &write.constructor {
                PythonBinding::Import(target) => {
                    imported.insert(target.clone());
                }
                PythonBinding::Class(path) => {
                    classes.insert(path.clone());
                }
                PythonBinding::Invalid => return None,
            }
        }
        if imported.len() == 1 && classes.is_empty() {
            return imported.into_iter().next().map(PythonTypeRef::Module);
        }
        if classes.len() == 1 && imported.is_empty() {
            return classes.into_iter().next().map(PythonTypeRef::Local);
        }
        None
    }

    fn annotation_type(&self, expr: &Expr) -> Option<PythonTypeRef> {
        self.type_string_in_scope(&type_name(expr)?, false)
    }

    fn type_string_in_scope(&self, raw: &str, allow_object: bool) -> Option<PythonTypeRef> {
        if raw.contains('.') {
            return self.qualified_type_in_scope(raw);
        }
        if self.wildcard_shadows(raw) {
            return None;
        }
        if self.writes(raw).is_some() {
            self.type_in_scope(raw)
        } else {
            (allow_object && raw == "object").then_some(PythonTypeRef::Object)
        }
    }

    fn qualified_type_in_scope(&self, raw: &str) -> Option<PythonTypeRef> {
        let (root, rest) = raw.split_once('.')?;
        if self.wildcard_shadows(root) {
            return None;
        }
        let writes = self.writes(root)?;
        let mut imported = BTreeSet::new();
        let mut classes = BTreeSet::new();
        for write in writes {
            match &write.constructor {
                PythonBinding::Import(target) => {
                    imported.insert(target.clone());
                }
                PythonBinding::Class(path) => {
                    classes.insert(path.clone());
                }
                PythonBinding::Invalid => return None,
            }
        }
        if imported.len() == 1 && classes.is_empty() {
            return Some(PythonTypeRef::Module(format!(
                "{}.{}",
                imported.into_iter().next()?,
                rest
            )));
        }
        if classes.len() == 1 && imported.is_empty() {
            return Some(PythonTypeRef::Local(raw.to_owned()));
        }
        None
    }
}

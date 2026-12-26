impl Reader<'_> {
    fn record_attribute(
        &mut self,
        local: &str,
        parts: Vec<&str>,
        attr: &ruff_python_ast::ExprAttribute,
    ) {
        let root = self.lookup(local).cloned().flatten();
        let start = self.file.bound.get(local).copied().unwrap_or_default();
        let offset = attr.attr.start().to_usize();
        let name = attr.attr.to_string();
        let mut suffix = String::new();
        for part in parts {
            suffix.push('.');
            suffix.push_str(part);
        }
        if start < self.file.stars.len()
            && !self
                .scopes
                .iter()
                .skip(1)
                .any(|scope| scope.modules.contains_key(local))
        {
            self.file.attributes.push(super::Attribute {
                local: local.to_owned(),
                stars: self.file.stars[start..].to_vec(),
                fallback: root.map(|module| module + &suffix),
                suffix,
                name,
                line: (self.file.newlines.partition_point(|end| *end < offset) + 1) as u32,
            });
        } else if let Some(module) = root {
            self.file.record((module + &suffix, name), offset);
        }
    }
}

impl<'a> Reader<'a> {
    fn direct_call(&mut self, call: &'a ruff_python_ast::ExprCall) -> bool {
        let Expr::Name(name) = &*call.func else {
            return false;
        };
        if self.scopes.len() != 1 || !self.file.declared.contains(name.id.as_str()) {
            return false;
        }
        let Some((function, called)) = self.deferred.iter_mut().rev().find_map(|body| match body {
            Deferred::Function { definition, called }
                if definition.name.as_str() == name.id.as_str() =>
            {
                Some((*definition, called))
            }
            _ => None,
        }) else {
            return false;
        };
        // Creating a coroutine or generator does not execute its body.
        if function.is_async
            || ruff_python_ast::helpers::any_over_body(&function.body, |expr| {
                matches!(expr, Expr::Yield(_) | Expr::YieldFrom(_))
            })
        {
            return false;
        }
        *called = true;
        let body = Deferred::Function {
            definition: function,
            called: false,
        };
        self.visit_arguments(&call.arguments);
        let outer = std::mem::replace(&mut self.deferred, vec![body]);
        self.finish_scope();
        self.deferred = outer;
        true
    }
}

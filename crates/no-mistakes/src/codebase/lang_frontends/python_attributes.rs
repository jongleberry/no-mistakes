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

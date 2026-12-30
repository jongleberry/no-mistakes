impl Reader<'_> {
    fn bind_member_write(&mut self, attr: &ruff_python_ast::ExprAttribute, offset: u32) {
        let owner = if let Expr::Name(name) = attr.value.as_ref() {
            self.lookup(name.id.as_str(), offset)
                .or_else(|| self.type_in_scope(name.id.as_str()))
        } else {
            None
        };
        if let Some(owner) = owner {
            self.member_writes
                .insert((type_identity(&owner).clone(), attr.attr.to_string()));
        } else {
            self.unknown_member_writes.insert(attr.attr.to_string());
        }
    }

    fn member_write_shadows(&self, owner: &PythonTypeRef, member: &str) -> bool {
        let owner = type_identity(owner);
        self.unknown_member_writes.contains(member)
            || self
                .member_writes
                .contains(&(owner.clone(), member.to_owned()))
    }
}

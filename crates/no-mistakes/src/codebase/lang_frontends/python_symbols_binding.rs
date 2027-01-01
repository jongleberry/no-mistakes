impl Reader<'_> {
    fn bind(&mut self, name: &str, owner: Option<PythonTypeRef>, _offset: u32) {
        let index = self.write_scope_index(name, self.scopes.len() - 1);
        self.write_at(
            index,
            name,
            Write {
                owner,
                constructor: PythonBinding::Invalid,
            },
        );
    }

    fn write_at(&mut self, index: usize, name: &str, write: Write) {
        self.scopes[index]
            .writes
            .entry(name.to_owned())
            .or_default()
            .push(write);
    }

    fn write_scope_index(&self, name: &str, fallback: usize) -> usize {
        let declaration_scope = self
            .scopes
            .iter()
            .rposition(|scope| !scope.comprehension)
            .unwrap_or(0);
        let declarations = &self.scopes[declaration_scope];
        if declarations.global_names.contains(name) {
            return 0;
        }
        if declarations.nonlocal_names.contains(name) {
            return self.nonlocal_scope_index(name, declaration_scope);
        }
        fallback
    }

    fn nonlocal_scope_index(&self, name: &str, declaration_scope: usize) -> usize {
        for index in (1..declaration_scope).rev() {
            if self.scopes[index].function && self.scopes[index].writes.contains_key(name) {
                return index;
            }
        }
        for index in (1..declaration_scope).rev() {
            if self.scopes[index].function {
                return index;
            }
        }
        0
    }

    fn bind_import(&mut self, name: &str, target: String, _offset: u32) {
        let index = self.write_scope_index(name, self.scopes.len() - 1);
        self.write_at(
            index,
            name,
            Write {
                owner: None,
                constructor: PythonBinding::Import(target),
            },
        );
    }

    fn bind_wildcard_import(&mut self) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.wildcard = true;
        }
    }

    fn bind_class(&mut self, name: &str, path: String, _offset: u32) {
        let index = self.write_scope_index(name, self.scopes.len() - 1);
        self.write_at(
            index,
            name,
            Write {
                owner: None,
                constructor: PythonBinding::Class(path),
            },
        );
    }

    fn writes(&self, name: &str) -> Option<&Vec<Write>> {
        let last = self.scopes.len() - 1;
        for (index, scope) in self.scopes.iter().enumerate().rev() {
            if scope.class && index != last {
                continue;
            }
            if let Some(writes) = scope.writes.get(name) {
                return ((!writes.is_empty()) && !scope.wildcard).then_some(writes);
            }
        }
        None
    }

    fn wildcard_shadows(&self, name: &str) -> bool {
        let last = self.scopes.len() - 1;
        for (index, scope) in self.scopes.iter().enumerate().rev() {
            if scope.class && index != last {
                continue;
            }
            if scope.writes.contains_key(name) {
                return scope.wildcard;
            }
        }
        false
    }

    fn lookup(&self, name: &str, _offset: u32) -> Option<PythonTypeRef> {
        let writes = self.writes(name)?;
        let mut owners = BTreeSet::new();
        if writes.iter().all(|write| {
            if let Some(owner) = &write.owner {
                owners.insert(type_identity(owner).clone());
                true
            } else {
                false
            }
        }) && owners.len() == 1
        {
            let owner = owners.into_iter().next()?;
            if writes
                .iter()
                .all(|write| matches!(write.owner, Some(PythonTypeRef::Constructed(_))))
            {
                return Some(PythonTypeRef::Constructed(Box::new(owner)));
            }
            return Some(owner);
        }
        None
    }

    fn bind_walrus(&mut self, name: &str, owner: Option<PythonTypeRef>, _offset: u32) {
        let index = self
            .scopes
            .iter()
            .rposition(|scope| !scope.comprehension)
            .unwrap_or(0);
        let index = self.write_scope_index(name, index);
        self.write_at(
            index,
            name,
            Write {
                owner,
                constructor: PythonBinding::Invalid,
            },
        );
    }

    fn bind_walrus_target(&mut self, target: &Expr, offset: u32) {
        if let Expr::Name(name) = target {
            self.bind_walrus(name.id.as_str(), None, offset);
        } else {
            self.bind_target(target, None, offset);
        }
    }

    fn bind_target(&mut self, target: &Expr, owner: Option<PythonTypeRef>, offset: u32) {
        match target {
            Expr::Name(name) => self.bind(name.id.as_str(), owner, offset),
            Expr::Tuple(tuple) => {
                for item in &tuple.elts {
                    self.bind_target(item, None, offset);
                }
            }
            Expr::List(list) => {
                for item in &list.elts {
                    self.bind_target(item, None, offset);
                }
            }
            Expr::Starred(star) => self.bind_target(&star.value, None, offset),
            Expr::Attribute(attr) => self.bind_member_write(attr, offset),
            _ => {}
        }
    }
}

fn type_identity(owner: &PythonTypeRef) -> &PythonTypeRef {
    match owner {
        PythonTypeRef::Constructed(inner) => type_identity(inner),
        _ => owner,
    }
}

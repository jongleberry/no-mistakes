impl Reader<'_> {
    fn bind(&mut self, name: &str, owner: Option<PythonTypeRef>, _offset: u32) {
        let scope = self.scopes.last_mut().expect("module scope");
        scope
            .writes
            .entry(name.to_owned())
            .or_default()
            .push(Write {
                owner,
                constructor: PythonBinding::Invalid,
            });
    }

    fn bind_root(&mut self, name: &str, owner: Option<PythonTypeRef>, _offset: u32) {
        self.scopes[0]
            .writes
            .entry(name.to_owned())
            .or_default()
            .push(Write {
                owner,
                constructor: PythonBinding::Invalid,
            });
    }

    fn bind_import(&mut self, name: &str, target: String, _offset: u32) {
        self.scopes
            .last_mut()
            .expect("module scope")
            .writes
            .entry(name.to_owned())
            .or_default()
            .push(Write {
                owner: None,
                constructor: PythonBinding::Import(target),
            });
    }

    fn bind_wildcard_import(&mut self) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.wildcard = true;
        }
    }

    fn bind_class(&mut self, name: &str, path: String, _offset: u32) {
        self.scopes
            .last_mut()
            .expect("module scope")
            .writes
            .entry(name.to_owned())
            .or_default()
            .push(Write {
                owner: None,
                constructor: PythonBinding::Class(path),
            });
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
                owners.insert(owner.clone());
                true
            } else {
                false
            }
        }) && owners.len() == 1
        {
            return owners.into_iter().next();
        }
        None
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
            _ => {}
        }
    }

    fn bind_pattern(&mut self, pattern: &ruff_python_ast::Pattern, offset: u32) {
        use ruff_python_ast::{MappingPatternItem, Pattern};
        match pattern {
            Pattern::MatchAs(as_) => {
                if let Some(pattern) = &as_.pattern {
                    self.bind_pattern(pattern, offset);
                }
                if let Some(name) = &as_.name {
                    self.bind(name.as_str(), None, offset);
                }
            }
            Pattern::MatchStar(star) => {
                if let Some(name) = &star.name {
                    self.bind(name.as_str(), None, offset);
                }
            }
            Pattern::MatchSequence(sequence) => {
                for pattern in &sequence.patterns {
                    self.bind_pattern(pattern, offset);
                }
            }
            Pattern::MatchMapping(mapping) => {
                for item in &mapping.items {
                    match item {
                        MappingPatternItem::KeyPatternPair { pattern, .. } => {
                            self.bind_pattern(pattern, offset);
                        }
                        MappingPatternItem::Rest(name) => {
                            self.bind(name.as_str(), None, offset);
                        }
                    }
                }
            }
            Pattern::MatchClass(class) => {
                for item in &class.arguments.items {
                    self.bind_pattern(item.pattern(), offset);
                }
            }
            Pattern::MatchOr(or) => {
                for pattern in &or.patterns {
                    self.bind_pattern(pattern, offset);
                }
            }
            Pattern::MatchValue(_) | Pattern::MatchSingleton(_) => {}
        }
    }
}

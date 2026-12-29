impl Reader<'_> {
    fn bind(&mut self, name: &str, owner: Option<String>, _offset: u32) {
        let scope = self.scopes.last_mut().expect("module scope");
        scope
            .writes
            .entry(name.to_owned())
            .or_default()
            .push(Write {
                owner,
                constructor: ConstructorWrite::Invalid,
            });
    }

    fn bind_root(&mut self, name: &str, owner: Option<String>, _offset: u32) {
        self.scopes[0]
            .writes
            .entry(name.to_owned())
            .or_default()
            .push(Write {
                owner,
                constructor: ConstructorWrite::Invalid,
            });
    }

    fn bind_import(&mut self, name: &str, _offset: u32) {
        self.scopes
            .last_mut()
            .expect("module scope")
            .writes
            .entry(name.to_owned())
            .or_default()
            .push(Write {
                owner: None,
                constructor: ConstructorWrite::Import,
            });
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
                constructor: ConstructorWrite::Class(path),
            });
    }

    fn writes(&self, name: &str) -> Option<&Vec<Write>> {
        let last = self.scopes.len() - 1;
        for (index, scope) in self.scopes.iter().enumerate().rev() {
            if scope.class && index != last {
                continue;
            }
            if let Some(writes) = scope.writes.get(name) {
                return (!writes.is_empty()).then_some(writes);
            }
        }
        None
    }

    fn lookup(&self, name: &str, _offset: u32) -> Option<String> {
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

    fn bind_target(&mut self, target: &Expr, owner: Option<String>, offset: u32) {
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

    fn comprehension(
        &mut self,
        generators: &[ruff_python_ast::Comprehension],
        expr: &Expr,
    ) {
        self.scopes.push(Scope::default());
        for generator in generators {
            self.bind_target(&generator.target, None, generator.start().to_u32());
        }
        walk_expr(self, expr);
        self.scopes.pop();
    }
}

#[derive(Default)]
struct BindingScan {
    globals: BTreeSet<String>,
    nonlocals: BTreeSet<String>,
}

impl BindingScan {
    fn read(tree: &ruff_python_ast::ModModule) -> Self {
        let mut scan = Self::default();
        scan.visit_body(&tree.body);
        scan
    }
}

impl<'a> Visitor<'a> for BindingScan {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Global(global) => {
                self.globals
                    .extend(global.names.iter().map(|name| name.to_string()));
            }
            Stmt::Nonlocal(nonlocal) => {
                self.nonlocals
                    .extend(nonlocal.names.iter().map(|name| name.to_string()));
            }
            _ => {}
        }
        walk_stmt(self, stmt);
    }
}

use super::Ranged;
use super::{conditional, name, BTreeMap, Expr, ModModule, Reader, Stmt, Urls};

pub(crate) fn read<'a>(tree: &'a ModModule, source: &'a str) -> Urls {
    let mut reader = Reader {
        source,
        newlines: source.match_indices('\n').map(|(pos, _)| pos).collect(),
        lists: BTreeMap::new(),
        identities: BTreeMap::new(),
        held: BTreeMap::new(),
        routers: BTreeMap::new(),
        registrations: BTreeMap::new(),
        conditional: Vec::new(),
        result: Urls::default(),
    };
    for stmt in &tree.body {
        match stmt {
            Stmt::Assign(a) => {
                reader.assigned_calls(&a.value);
                for target in &a.targets {
                    reader.write(target, &a.value);
                }
            }
            Stmt::AnnAssign(a) => {
                if let Some(value) = a.value.as_deref() {
                    reader.assigned_calls(value);
                    reader.write(&a.target, value);
                }
            }
            Stmt::AugAssign(a) => {
                reader.assigned_calls(&a.value);
                if let Expr::Name(target) = a.target.as_ref() {
                    let value =
                        (a.op == ruff_python_ast::Operator::Add).then_some(a.value.as_ref());
                    reader.mutate(target.id.as_str(), value, a);
                }
            }
            Stmt::ImportFrom(import) => {
                if import.names.iter().any(|alias| {
                    matches!(
                        alias.asname.as_ref().unwrap_or(&alias.name).as_str(),
                        "urlpatterns" | "*"
                    )
                }) {
                    // A wildcard can replace urlpatterns. Carry the gap with
                    // the list so copies inherit it and local replacements drop it.
                    reader.identities.remove("urlpatterns");
                    reader.result = Urls::default();
                    reader.gap(import);
                }
            }
            Stmt::Expr(e) => {
                reader.call(&e.value);
            }
            _ => conditional::check(stmt, &mut reader),
        }
    }
    reader.expand();
    reader.result.gaps.extend(reader.conditional);
    reader.result.published = reader.identities.contains_key("urlpatterns");
    reader.result.gaps.sort();
    reader.result.gaps.dedup();
    reader.result
}

impl<'a> Reader<'a> {
    fn call(&mut self, expr: &'a Expr) {
        let Expr::Call(call) = expr else {
            return;
        };
        let Expr::Attribute(method) = call.func.as_ref() else {
            return self.check_arguments(call);
        };
        let Expr::Name(target) = method.value.as_ref() else {
            return self.check_arguments(call);
        };
        let key = target.id.as_str();
        if (key == "urlpatterns" || self.lists.contains_key(key))
            && matches!(method.attr.as_str(), "append" | "extend")
            && call.arguments.keywords.is_empty()
        {
            if let [value] = call.arguments.args.as_ref() {
                return self.mutate(key, Some(value), call);
            }
        }
        self.check_arguments(call);
        if method.attr.as_str() == "register" {
            if let Some(&id) = self.routers.get(key) {
                self.registrations.entry(id).or_default().push(call);
            }
        } else {
            self.mutate(key, None, call);
        }
    }

    pub(super) fn mutate(&mut self, key: &str, value: Option<&Expr>, node: &impl super::Ranged) {
        let saved = if key == "urlpatterns" {
            None
        } else {
            let Some(list) = self.lists.remove(key) else {
                return;
            };
            Some(std::mem::replace(&mut self.result, list))
        };
        if let Some(value) = value {
            self.patterns(value, "");
        } else {
            self.gap(node);
        }
        let updated = if let Some(saved) = saved {
            std::mem::replace(&mut self.result, saved)
        } else {
            self.result.clone()
        };
        if let Some(held) = self
            .identities
            .get(key)
            .and_then(|id| self.held.get_mut(id))
        {
            *held = updated.clone();
        }
        // Mutation affects all references to this list. A fresh assignment
        // gets a new identity, leaving earlier references intact.
        for (&alias, id) in &self.identities {
            if self.identities.get(key) == Some(id) {
                if alias == "urlpatterns" {
                    self.result = updated.clone();
                } else {
                    self.lists.insert(alias, updated.clone());
                }
            }
        }
    }

    fn write(&mut self, target: &'a Expr, value: &Expr) {
        match target {
            Expr::Name(id) => self.assign(id.id.as_str(), value),
            Expr::Subscript(sub) => {
                let Expr::Name(id) = sub.value.as_ref() else {
                    return;
                };
                let key = id.id.as_str();
                let full = matches!(sub.slice.as_ref(), Expr::Slice(s)
                    if s.lower.is_none() && s.upper.is_none() && s.step.is_none());
                if key == "urlpatterns" {
                    self.result = Urls::default();
                } else if let Some(list) = self.lists.get_mut(key) {
                    *list = Urls::default();
                }
                self.mutate(key, full.then_some(value), target);
            }
            _ => self.uncertain(target, target),
        }
    }

    fn assign(&mut self, key: &'a str, value: &Expr) {
        let id = match value {
            Expr::Name(n) => self.identities.get(n.id.as_str()).copied(),
            _ => None,
        };
        self.identities
            .insert(key, id.unwrap_or_else(|| value.start().to_usize()));
        self.bind_router(key, value);
        let main = key == "urlpatterns";
        if !main
            && !matches!(
                value,
                Expr::List(_) | Expr::Tuple(_) | Expr::BinOp(_) | Expr::Name(_)
            )
        {
            self.lists.remove(key);
            return;
        }
        if !main && matches!(value, Expr::Name(n) if n.id.as_str() == "urlpatterns") {
            self.lists.insert(key, self.result.clone());
            return;
        }
        let previous = std::mem::take(&mut self.result);
        // Evaluate the RHS against the old bindings, including a starred
        // copy of urlpatterns assigned to a different name.
        self.lists.insert("urlpatterns", previous);
        self.patterns(value, "");
        let previous = self.lists.remove("urlpatterns").expect("saved patterns");
        if !main {
            self.lists
                .insert(key, std::mem::replace(&mut self.result, previous));
        }
    }

    pub(super) fn named(&mut self, expr: &Expr, prefix: &str) {
        let Some(list) = name(expr).and_then(|key| self.lists.get(key)) else {
            return self.gap(expr);
        };
        self.result.append(list, prefix);
    }
}

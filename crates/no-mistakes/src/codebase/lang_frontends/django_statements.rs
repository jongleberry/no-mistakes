use super::Ranged;
use super::{conditional, name, BTreeMap, Expr, ModModule, Reader, Stmt, Urls};

pub(crate) fn read<'a>(tree: &'a ModModule, source: &'a str) -> Urls {
    let mut reader = Reader {
        source,
        newlines: source.match_indices('\n').map(|(pos, _)| pos).collect(),
        lists: BTreeMap::new(),
        identities: BTreeMap::new(),
        routers: BTreeMap::new(),
        conditional: Vec::new(),
        result: Urls::default(),
    };
    for stmt in &tree.body {
        match stmt {
            Stmt::Assign(a) => {
                for target in &a.targets {
                    let Expr::Name(id) = target else { continue };
                    reader.assign(id.id.as_str(), &a.value);
                }
            }
            Stmt::AnnAssign(a) => {
                if let (Expr::Name(id), Some(value)) = (a.target.as_ref(), a.value.as_deref()) {
                    reader.assign(id.id.as_str(), value);
                }
            }
            Stmt::AugAssign(a) => {
                if let Expr::Name(target) = a.target.as_ref() {
                    let value =
                        (a.op == ruff_python_ast::Operator::Add).then_some(a.value.as_ref());
                    reader.mutate(target.id.as_str(), value, a);
                }
            }
            Stmt::ImportFrom(import) => {
                if import.names.iter().any(|alias| {
                    alias.asname.as_ref().unwrap_or(&alias.name).as_str() == "urlpatterns"
                }) {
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
    reader.result.gaps.extend(reader.conditional);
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
            return;
        };
        let Expr::Name(target) = method.value.as_ref() else {
            return;
        };
        let key = target.id.as_str();
        if method.attr.as_str() == "register" {
            if let Some(router) = self.routers.get_mut(key) {
                router.push(call);
            }
        } else {
            let value = match (method.attr.as_str(), call.arguments.args.as_ref()) {
                ("append" | "extend", [value]) => Some(value),
                _ => None,
            };
            self.mutate(key, value, call);
        }
    }

    fn mutate(&mut self, key: &'a str, value: Option<&Expr>, node: &impl super::Ranged) {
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

    fn assign(&mut self, key: &'a str, value: &Expr) {
        let id = match value {
            Expr::Name(n) => self.identities.get(n.id.as_str()).copied(),
            _ => None,
        };
        self.identities
            .insert(key, id.unwrap_or_else(|| value.start().to_usize()));
        self.routers.remove(key);
        if let Expr::Call(call) = value {
            if matches!(name(&call.func), Some("DefaultRouter" | "SimpleRouter")) {
                self.routers.insert(key, Vec::new());
            }
        }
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
        if main {
            self.lists.insert(key, previous);
            self.patterns(value, "");
            self.lists.remove(key);
        } else {
            self.patterns(value, "");
            self.lists
                .insert(key, std::mem::replace(&mut self.result, previous));
        }
    }

    pub(super) fn named(&mut self, expr: &Expr, prefix: &str) {
        let Some(list) = name(expr).and_then(|key| self.lists.get(key)) else {
            return self.gap(expr);
        };
        self.result
            .routes
            .extend(list.routes.iter().cloned().map(|mut route| {
                route.path.insert_str(0, prefix);
                route
            }));
        self.result.includes.extend(
            list.includes
                .iter()
                .map(|(path, module, line)| (format!("{prefix}{path}"), module.clone(), *line)),
        );
        self.result.gaps.extend(list.gaps.iter().cloned());
    }
}

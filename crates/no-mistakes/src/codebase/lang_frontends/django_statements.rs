use super::{conditional, name, BTreeMap, Expr, ModModule, Reader, Stmt, Urls};

pub(crate) fn read<'a>(tree: &'a ModModule, source: &'a str) -> Urls {
    let mut reader = Reader {
        source,
        newlines: source.match_indices('\n').map(|(pos, _)| pos).collect(),
        lists: BTreeMap::new(),
        routers: BTreeMap::new(),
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
            Stmt::AugAssign(a) if name(&a.target) == Some("urlpatterns") => {
                reader.patterns(&a.value, "");
            }
            Stmt::Expr(e) => {
                let Expr::Call(call) = e.value.as_ref() else {
                    continue;
                };
                let Expr::Attribute(method) = call.func.as_ref() else {
                    continue;
                };
                if name(&method.value) == Some("urlpatterns") {
                    match (method.attr.as_str(), call.arguments.args.as_ref()) {
                        ("append" | "extend", [value]) => reader.patterns(value, ""),
                        _ => reader.gap(call),
                    }
                } else if method.attr.as_str() == "register" {
                    if let Some(router) =
                        name(&method.value).and_then(|key| reader.routers.get_mut(key))
                    {
                        router.push(call);
                    }
                }
            }
            _ => conditional::check(stmt, &mut reader),
        }
    }
    reader.result
}

impl<'a> Reader<'a> {
    fn assign(&mut self, key: &'a str, value: &Expr) {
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

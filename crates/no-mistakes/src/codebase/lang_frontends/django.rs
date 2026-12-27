//! Statically known Django URL configurations, collected from the shared Ruff tree.
use crate::codebase::lang_frontends::{LangFactMap, NativeRouteFact};
use ruff_python_ast::{Expr, ExprCall, ModModule, Stmt};
use ruff_text_size::Ranged;
use std::collections::BTreeMap;

#[path = "django_conditional.rs"]
mod conditional;
#[path = "django_mount.rs"]
mod mounts;
pub(crate) use mounts::mount;

#[derive(Default)]
pub(crate) struct Urls {
    pub(crate) routes: Vec<NativeRouteFact>,
    includes: Vec<(String, String, usize)>,
    gaps: Vec<(usize, String)>,
}

struct Reader<'a> {
    source: &'a str,
    newlines: Vec<usize>,
    routers: BTreeMap<&'a str, Vec<&'a ExprCall>>,
    result: Urls,
}

fn literal(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::StringLiteral(value) => Some(value.value.to_str()),
        _ => None,
    }
}

fn name(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::Name(n) => Some(n.id.as_str()),
        Expr::Attribute(a) => Some(a.attr.as_str()),
        _ => None,
    }
}

pub(crate) fn read<'a>(tree: &'a ModModule, source: &'a str) -> Urls {
    let mut reader = Reader {
        source,
        newlines: source.match_indices('\n').map(|(pos, _)| pos).collect(),
        routers: BTreeMap::new(),
        result: Urls::default(),
    };
    for stmt in &tree.body {
        match stmt {
            Stmt::Assign(a) => {
                for target in &a.targets {
                    let Expr::Name(id) = target else { continue };
                    if id.id.as_str() == "urlpatterns" {
                        reader.patterns(&a.value, "");
                    } else if let Expr::Call(call) = a.value.as_ref() {
                        if matches!(name(&call.func), Some("DefaultRouter" | "SimpleRouter")) {
                            reader.routers.insert(id.id.as_str(), Vec::new());
                        }
                    }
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

impl Reader<'_> {
    fn line(&self, node: &impl Ranged) -> usize {
        self.newlines
            .partition_point(|offset| *offset < node.start().to_usize())
            + 1
    }

    fn gap(&mut self, node: &impl Ranged) {
        self.result
            .gaps
            .push((self.line(node), "Unresolved Django URL pattern".into()));
    }

    fn patterns(&mut self, expr: &Expr, prefix: &str) {
        match expr {
            Expr::List(items) => self.items(&items.elts, prefix),
            Expr::Tuple(items) => self.items(&items.elts, prefix),
            Expr::BinOp(sum) if sum.op == ruff_python_ast::Operator::Add => {
                self.patterns(&sum.left, prefix);
                self.patterns(&sum.right, prefix);
            }
            Expr::Attribute(a) if a.attr.as_str() == "urls" => {
                let Some(calls) = name(&a.value)
                    .and_then(|key| self.routers.get(key))
                    .cloned()
                else {
                    return self.gap(expr);
                };
                for call in calls {
                    if self.register(call, prefix).is_none() {
                        self.gap(call);
                    }
                }
            }
            Expr::Call(call) if self.path(call, prefix).is_some() => {}
            _ => self.gap(expr),
        }
    }

    fn items(&mut self, items: &[Expr], prefix: &str) {
        for item in items {
            self.patterns(item, prefix);
        }
    }

    fn path(&mut self, call: &ExprCall, prefix: &str) -> Option<()> {
        let args = &call.arguments.args;
        let raw = literal(args.first()?)?;
        let segment = match name(&call.func)? {
            "path" => raw,
            "re_path" => {
                let raw = raw.strip_prefix('^').unwrap_or(raw);
                simple(raw.strip_suffix('$').unwrap_or(raw))?
            }
            _ => return None,
        };
        let path = format!("{prefix}{segment}");
        let handler = args.get(1)?;
        if let Expr::Call(include) = handler {
            if name(&include.func) == Some("include") {
                let target = include.arguments.args.first()?;
                if let Some(module) = literal(target) {
                    self.result
                        .includes
                        .push((path, module.into(), self.line(call)));
                } else {
                    self.patterns(target, &path);
                }
                return Some(());
            }
        }
        self.route(call, path, handler);
        Some(())
    }

    fn register(&mut self, call: &ExprCall, prefix: &str) -> Option<()> {
        let args = &call.arguments.args;
        let resource = simple(literal(args.first()?)?)?.trim_matches('/');
        let view = args.get(1)?;
        let path = format!("{prefix}{resource}");
        self.route(call, path.clone(), view);
        self.route(call, format!("{path}/:pk"), view);
        Some(())
    }

    fn route(&mut self, call: &ExprCall, path: String, view: &Expr) {
        let view = match view {
            Expr::Call(call) if name(&call.func) == Some("as_view") => call.func.as_ref(),
            _ => view,
        };
        self.result.routes.push(NativeRouteFact {
            method: "*".into(),
            path,
            handler: self.source[view.start().to_usize()..view.end().to_usize()].into(),
            line: self.line(call),
            implicit_head: false,
        });
    }
}

fn simple(raw: &str) -> Option<&str> {
    raw.chars()
        .all(|c| c.is_alphanumeric() || "-_/".contains(c))
        .then_some(raw)
}

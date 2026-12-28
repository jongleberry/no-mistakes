//! Statically known Django URL configurations, collected from the shared Ruff tree.
use crate::codebase::lang_frontends::{LangFactMap, NativeRouteFact};
use ruff_python_ast::{Expr, ExprCall, ModModule, Stmt};
use ruff_text_size::Ranged;
use std::collections::BTreeMap;

#[path = "django_conditional.rs"]
mod conditional;
#[path = "django_lists.rs"]
mod lists;
#[path = "django_mount.rs"]
mod mounts;
pub(in crate::codebase::lang_frontends::python) use mounts::mount;

#[derive(Default, Clone)]
pub(crate) struct Urls {
    published: bool,
    pub(crate) routes: Vec<NativeRouteFact>,
    includes: Vec<(Option<String>, String, usize)>,
    live: Vec<(String, usize, usize)>,
    gaps: Vec<(usize, String)>,
}

struct Reader<'a> {
    source: &'a str,
    newlines: Vec<usize>,
    routers: BTreeMap<&'a str, usize>,
    registrations: BTreeMap<usize, Vec<&'a ExprCall>>,
    lists: BTreeMap<&'a str, Urls>,
    identities: BTreeMap<&'a str, usize>,
    held: BTreeMap<usize, Urls>,
    conditional: Vec<(usize, String)>,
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

#[path = "django_statements.rs"]
mod statements;
pub(crate) use statements::read;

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
            Expr::Name(_) => self.named(expr, prefix),
            Expr::List(items) => self.items(&items.elts, prefix),
            Expr::Tuple(items) => self.items(&items.elts, prefix),
            Expr::BinOp(sum) if sum.op == ruff_python_ast::Operator::Add => {
                self.patterns(&sum.left, prefix);
                self.patterns(&sum.right, prefix);
            }
            Expr::Attribute(a) if a.attr.as_str() == "urls" => {
                let Some(calls) = name(&a.value)
                    .and_then(|key| self.routers.get(key))
                    .and_then(|id| self.registrations.get(id))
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
            Expr::Starred(item) => self.patterns(&item.value, prefix),
            Expr::Call(call) => match name(&call.func) {
                Some("format_suffix_patterns") => {
                    if let Some(value) = call.arguments.args.first() {
                        self.patterns(value, prefix);
                    }
                    self.result.gaps.push((
                        self.line(call),
                        "Unresolved Django format suffix variants".into(),
                    ));
                }
                Some("i18n_patterns") => {
                    self.items(&call.arguments.args, prefix);
                    self.result.gaps.push((
                        self.line(call),
                        "Unresolved Django language prefixes".into(),
                    ));
                }
                _ if self.path(call, prefix).is_some() => {}
                _ => self.gap(expr),
            },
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
        let raw = literal(args.first()?);
        let segment = match name(&call.func)? {
            "path" => raw,
            "re_path" => raw.and_then(|s| simple(s.strip_prefix('^')?.strip_suffix('$')?)),
            _ => return None,
        };
        let path = segment
            .filter(|s| !s.split('/').any(lists::unsupported_segment))
            .map(|s| format!("{prefix}{s}"));
        let handler = args.get(1)?;
        if let Expr::Call(include) = handler {
            if name(&include.func) == Some("include") {
                let target = match include.arguments.args.first()? {
                    Expr::Tuple(tuple)
                        if tuple.elts.len() == 2 && literal(&tuple.elts[1]).is_some() =>
                    {
                        &tuple.elts[0]
                    }
                    other => other,
                };
                if let Some(module) = literal(target) {
                    self.result
                        .includes
                        .push((path, module.into(), self.line(call)));
                } else {
                    let path = path?;
                    if !self.hold(target, &path) {
                        self.patterns(target, &path);
                    }
                }
                return Some(());
            }
        }
        self.route(call, path?, handler);
        Some(())
    }

    fn register(&mut self, call: &ExprCall, prefix: &str) -> Option<()> {
        let args = &call.arguments.args;
        let resource = simple(literal(args.first()?)?)?.trim_matches('/');
        let view = args.get(1)?;
        let path = format!("{prefix}{resource}");
        self.route(call, path.clone(), view);
        let detail = if resource.is_empty() {
            format!("{prefix}:pk")
        } else {
            format!("{path}/:pk")
        };
        self.route(call, detail, view);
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

use super::{normalize_path, Loader};
use ruff_python_ast::{Expr, Operator};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

impl Loader<'_> {
    pub(super) fn named(&self, expr: &Expr, expected: &str) -> bool {
        match expr {
            Expr::Name(name) => self
                .scope
                .imports
                .get(name.id.as_str())
                .is_some_and(|values| values.contains(expected)),
            Expr::Attribute(attr) => expected.rsplit_once('.').is_some_and(|(prefix, suffix)| {
                attr.attr.as_str() == suffix && self.named(&attr.value, prefix)
            }),
            _ => false,
        }
    }

    pub(super) fn paths_for(&self, expr: &Expr) -> BTreeSet<PathBuf> {
        match expr {
            Expr::List(list) => list
                .elts
                .iter()
                .flat_map(|item| self.paths_for(item))
                .collect(),
            Expr::Tuple(tuple) => tuple
                .elts
                .iter()
                .flat_map(|item| self.paths_for(item))
                .collect(),
            Expr::Named(named) => self.paths_for(&named.value),
            Expr::Starred(star) => self.paths_for(&star.value),
            Expr::BinOp(join) if join.op == Operator::Add => {
                let mut paths = self.paths_for(&join.left);
                paths.extend(self.paths_for(&join.right));
                paths
            }
            Expr::If(branch) => {
                let mut paths = self.paths_for(&branch.body);
                paths.extend(self.paths_for(&branch.orelse));
                paths
            }
            Expr::Call(call) if self.named(&call.func, "pytest.param") => call
                .arguments
                .args
                .iter()
                .flat_map(|arg| self.paths_for(arg))
                .collect(),
            Expr::Call(call) => {
                if let Some(paths) = self.call_paths.get(&call.arguments.range.start()) {
                    return paths.clone();
                }
                if let Expr::Attribute(attr) = call.func.as_ref() {
                    if attr.attr.as_str() == "resolve" {
                        return self
                            .paths_for(&attr.value)
                            .iter()
                            .map(|p| normalize_path(p))
                            .collect();
                    }
                }
                let [arg] = call.arguments.args.as_ref() else {
                    return BTreeSet::new();
                };
                match self.named(&call.func, "pathlib.Path") {
                    true if matches!(arg, Expr::Name(n) if n.id.as_str()=="__file__") => {
                        BTreeSet::from([self.file.clone()])
                    }
                    _ if matches!(call.func.as_ref(), Expr::Name(n) if n.id.as_str()=="str") => {
                        self.paths_for(arg)
                    }
                    _ => BTreeSet::new(),
                }
            }
            Expr::BinOp(join) if join.op == Operator::Div => {
                let Expr::StringLiteral(name) = join.right.as_ref() else {
                    return BTreeSet::new();
                };
                let part = Path::new(name.value.to_str());
                if part.is_absolute() {
                    return BTreeSet::new();
                }
                self.paths_for(&join.left)
                    .iter()
                    .map(|p| p.join(part))
                    .collect()
            }
            Expr::Attribute(attr)
                if attr.attr.as_str() == "param"
                    && matches!(attr.value.as_ref(),Expr::Name(n) if n.id.as_str()=="request") =>
            {
                self.scope
                    .paths
                    .get("request.param")
                    .cloned()
                    .unwrap_or_default()
            }
            Expr::Attribute(attr) if matches!(attr.value.as_ref(),Expr::Name(n) if n.id.as_str()=="self") => {
                self.scope
                    .attributes
                    .get(attr.attr.as_str())
                    .cloned()
                    .unwrap_or_default()
            }
            Expr::Attribute(attr) if attr.attr.as_str() == "parent" => self
                .paths_for(&attr.value)
                .iter()
                .filter_map(|p| p.parent().map(Path::to_owned))
                .collect(),
            Expr::Name(name) => self
                .scope
                .paths
                .get(name.id.as_str())
                .cloned()
                .unwrap_or_default(),
            _ => BTreeSet::new(),
        }
    }
}

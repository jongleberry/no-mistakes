use super::super::{Expr, Mark, Stmt, SwitchArm};
use super::val::{Path, Val};
use super::{Machine, MAX_EMBEDDED_SQL_VARIANTS};

impl Machine<'_> {
    /// Runs `stmts` on every live path. A returned path skips the rest.
    pub(super) fn block(&mut self, stmts: &[Stmt], paths: Vec<Path>) -> Option<Vec<Path>> {
        let mut paths = paths;
        for statement in stmts {
            let mut next = Vec::with_capacity(paths.len());
            for path in paths {
                if path.returned.is_some() {
                    next.push(path);
                } else {
                    next.extend(self.statement(statement, path)?);
                }
            }
            if crate::embedded::forms_limit::over(next.len(), MAX_EMBEDDED_SQL_VARIANTS) {
                return None;
            }
            paths = next;
        }
        Some(paths)
    }

    fn statement(&mut self, statement: &Stmt, path: Path) -> Option<Vec<Path>> {
        match statement {
            Stmt::Let(name, init) => Some(
                self.eval(init, path)?
                    .into_iter()
                    .map(|(mut path, value)| {
                        path.bind(name, value);
                        path
                    })
                    .collect(),
            ),
            Stmt::Expr(expr) => Some(
                self.eval_statement(expr, path)?
                    .into_iter()
                    .map(|(path, _)| path)
                    .collect(),
            ),
            Stmt::If(test, then, otherwise) => {
                let mut out = Vec::new();
                for (mut path, truth) in self.test(test, path)? {
                    path.push_scope();
                    let taken = if truth { then } else { otherwise };
                    for mut done in self.block(taken, vec![path])? {
                        done.pop_scope();
                        out.push(done);
                    }
                }
                Some(out)
            }
            Stmt::Return(None, _) => Some(vec![returned(path, Val::Undef)]),
            Stmt::Return(Some(expr), mark) => Some(
                self.eval(expr, path)?
                    .into_iter()
                    .map(|(path, value)| {
                        let value = self.with_provenance(value, *mark);
                        returned(path, value)
                    })
                    .collect(),
            ),
            Stmt::LengthGuard(name, max) => super::loops::bounded_arrays(path, name, *max),
            Stmt::BoundFilter(filter) => self.bound_filter(filter, path),
            Stmt::Throw => Some(Vec::new()),
            Stmt::ForOf(name, iterable, body) => self.for_of(name, iterable, body, path),
            Stmt::Switch(discriminant, arms, default) => {
                self.switch(discriminant, arms, default.as_ref(), path)
            }
            Stmt::Destructure(..) | Stmt::Try(..) | Stmt::Opaque => None,
        }
    }

    /// Unknown selectors keep every arm. Past the cap the call abstains.
    #[rustfmt::skip]
    fn switch(&mut self, discriminant: &Expr, arms: &[SwitchArm], default: Option<&Expr>, path: Path) -> Option<Vec<Path>> {
        let mut out = Vec::new();
        for (path, selector) in self.eval(discriminant, path)? {
            match selector {
                Val::Str(text) => {
                    if let Some(arm) = arms.iter().find(|arm| arm.cases.iter().any(|case| case == &text.value)) {
                        out.extend(self.switch_arm(arm, path)?);
                    } else if let Some(default) = default {
                        out.extend(self.switch_default(default,path)?);
                    }
                }
                selector if selector.is_unknown() => {
                    for arm in arms { out.extend(self.switch_arm(arm, path.clone())?); }
                    if let Some(default) = default {
                        out.extend(self.switch_default(default,path)?);
                    }
                }
                _ => {
                    if let Some(default) = default {
                        out.extend(self.switch_default(default,path)?);
                    }
                }
            }
            if crate::embedded::forms_limit::over(out.len(), MAX_EMBEDDED_SQL_VARIANTS) { return None; }
        }
        Some(out)
    }

    fn switch_default(&mut self, value: &Expr, path: Path) -> Option<Vec<Path>> {
        let returns = super::super::lower::selection::completes(value);
        let values = self.eval(value, path)?;
        if returns {
            Some(
                values
                    .into_iter()
                    .map(|(path, value)| returned(path, value))
                    .collect(),
            )
        } else {
            values.is_empty().then_some(Vec::new())
        }
    }

    #[rustfmt::skip]
    fn switch_arm(&mut self, arm: &SwitchArm, path: Path) -> Option<Vec<Path>> {
        Some(self.eval(&arm.value, path)?.into_iter().map(|(path, value)| {
            returned(path, self.with_provenance(value, arm.mark))
        }).collect())
    }
}

fn returned(mut path: Path, value: Val) -> Path {
    path.returned = Some(value);
    path
}

impl Machine<'_> {
    /// A string produced from caller data reads from the returning expression.
    fn with_provenance(&self, value: Val, mark: Mark) -> Val {
        match value {
            Val::Str(mut text) if text.prov.is_none() => {
                text.prov = self.plain_text(&text.value, mark);
                Val::Str(text)
            }
            Val::Obj(mut obj) if !obj.open => {
                for (key, prop) in std::sync::Arc::make_mut(&mut obj.props) {
                    if key == "text" {
                        if let Val::Str(text) = prop {
                            if text.prov.is_none() {
                                text.prov = self.plain_text(&text.value, mark);
                            }
                        }
                    }
                }
                Val::Obj(obj)
            }
            other => other,
        }
    }
}

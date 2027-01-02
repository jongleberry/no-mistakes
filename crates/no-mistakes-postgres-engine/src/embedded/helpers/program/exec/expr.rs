use super::super::Expr;
use super::val::{Path, Text, Val};
use super::{Machine, MAX_EMBEDDED_SQL_VARIANTS};

type Forks = Vec<(Path, Val)>;

impl Machine<'_> {
    /// Every value `expr` can take, each with the path that produced it.
    pub(super) fn eval(&mut self, expr: &Expr, path: Path) -> Option<Forks> {
        let forks = match expr {
            Expr::Join(mark, end, columns, _) => {
                self.eval_join(*mark, *end, columns.as_deref(), path)
            }
            Expr::Lit(_)
            | Expr::Bool(_)
            | Expr::Null
            | Expr::Undefined
            | Expr::Num
            | Expr::Number(_)
            | Expr::RegexRejection(_)
            | Expr::DateInstance(_)
            | Expr::Ident(_) => return self.eval_leaf(expr, path),
            Expr::Template(pieces, holes) => self.eval_template(pieces, holes, path),
            Expr::HasKey(name, key) => has_key(path, name, key),
            Expr::RawSql(pieces, holes) => self
                .eval_template(pieces, holes, path)
                .and_then(raw_builders),
            Expr::Sql(pieces, holes, parameterizes_all) => {
                self.eval_sql(pieces, holes, path, *parameterizes_all)
            }
            Expr::Append(target, arg, mark) => self.eval_append(target, arg, *mark, path),
            Expr::Call(name, args, mark) => self.call(name, args, path, false, *mark),
            Expr::Member(object, property) => self.eval_member(object, property, path),
            // Computed reads are currently emitted only by the low projector.
            Expr::ComputedMember(..) => None,
            Expr::Object(entries) => self.eval_object(entries, path),
            Expr::Array(elements) => self.eval_array(elements, path),
            Expr::Cond(test, then, otherwise) => self.eval_cond(test, then, otherwise, path),
            Expr::And(left, right) => self.eval_logic(left, right, false, path),
            Expr::Or(left, right) => self.eval_logic(left, right, true, path),
            Expr::Nullish(left, right) => self.eval_nullish(left, right, path),
            Expr::Not(inner) => self.eval_not(inner, path),
            Expr::Eq(left, right, strict, negate) => {
                self.eval_eq(left, right, *strict, *negate, path)
            }
            Expr::Add(left, right) => self.eval_add(left, right, path),
            Expr::Pure(args) => {
                let refs: Vec<&Expr> = args.iter().collect();
                self.eval_all(&refs, path).map(|paths| {
                    paths
                        .into_iter()
                        .map(|(path, _)| (path, Val::Plain))
                        .collect()
                })
            }
            Expr::Typeof(inner) => self.eval_typeof(inner, path),
            Expr::ReadOnly(..)
            | Expr::Await(..)
            | Expr::Callback(..)
            | Expr::Method(..)
            | Expr::Opaque => return None,
        }?;
        (!crate::embedded::forms_limit::over(forks.len(), MAX_EMBEDDED_SQL_VARIANTS))
            .then_some(forks)
    }

    /// Literals and identifiers: exactly one fork, never capped.
    fn eval_leaf(&mut self, expr: &Expr, path: Path) -> Option<Forks> {
        let single = |path: Path, value: Val| Some(vec![(path, value)]);
        match expr {
            Expr::Lit(text) => {
                let value = Val::Str(Text {
                    value: text.sql.clone(),
                    prov: Some(self.stamped(text)),
                });
                single(path, value)
            }
            Expr::Bool(value) => single(path, Val::Bool(*value)),
            Expr::Null => single(path, Val::Null),
            Expr::Undefined => single(path, Val::Undef),
            Expr::Num => single(path, Val::Scalar),
            Expr::Number(bits) => single(path, Val::Num(*bits)),
            // A failed regex guard throws. A continuation keeps the exact
            // input, and a primitive string cannot be a Date instance.
            Expr::RegexRejection(name) | Expr::DateInstance(name) => {
                let Val::Str(_) = path.lookup(name)? else {
                    return None;
                };
                let result = match expr {
                    Expr::RegexRejection(_) => Val::Typed(super::super::ScalarType::Boolean),
                    _ => Val::Bool(false),
                };
                single(path, result)
            }
            Expr::Ident(name) => {
                if let Some(value) = path.lookup(name).cloned() {
                    return single(path, value);
                }
                let mut path = path;
                if let Some(text) = self.callees.constant_fragment(name, None) {
                    let value = path.lend(text);
                    return single(path, value);
                }
                // A constant the module proves plain binds like one of the
                // file's own; a fragment without complete text stays free, so
                // a strict run reports it instead of binding it as a scalar.
                let value = if self.callees.scalar_constant(name) {
                    Val::Scalar
                } else {
                    Val::Free
                };
                single(path, value)
            }
            _ => None,
        }
    }

    /// Evaluates `exprs` in order; every combination of their forks.
    pub(super) fn eval_all(
        &mut self,
        exprs: &[&Expr],
        path: Path,
    ) -> Option<Vec<(Path, Vec<Val>)>> {
        let mut states = vec![(path, Vec::with_capacity(exprs.len()))];
        for expr in exprs {
            let mut next = Vec::new();
            for (path, done) in states {
                for (path, value) in self.eval(expr, path)? {
                    let mut done = done.clone();
                    done.push(value);
                    next.push((path, done));
                }
            }
            if crate::embedded::forms_limit::over(next.len(), MAX_EMBEDDED_SQL_VARIANTS) {
                return None;
            }
            states = next;
        }
        Some(states)
    }

    /// A statement's expression, evaluated for its effects. A call that cannot be
    /// run is ignored when its helper is silent, in a strict run when
    /// `keeps_builders` accepts it, and otherwise only in a run that is not strict,
    /// which then no longer knows the builders it can reach.
    pub(super) fn eval_statement(&mut self, expr: &Expr, path: Path) -> Option<Forks> {
        match expr {
            Expr::Call(name, args, mark) => self.call(name, args, path, true, *mark),
            _ => self.eval(expr, path),
        }
    }
}

fn has_key(path: Path, name: &str, key: &str) -> Option<Forks> {
    let value = match path.lookup(name)? {
        Val::Obj(obj) if obj.props.iter().any(|(field, _)| field == key) => Val::Bool(true),
        // A missing own property says nothing about the prototype.
        Val::Unknown | Val::Plain => Val::Plain,
        _ => return None,
    };
    Some(vec![(path, value)])
}

fn raw_builders(mut values: Forks) -> Option<Forks> {
    for (path, value) in &mut values {
        let Val::Str(Text {
            prov: Some(text), ..
        }) = value
        else {
            return None;
        };
        *value = path.new_builder(text.clone(), None);
    }
    Some(values)
}

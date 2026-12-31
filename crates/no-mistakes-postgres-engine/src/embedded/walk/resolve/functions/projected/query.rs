use crate::embedded::helpers::program::{Entry, Expr, Program, Stmt};

impl Program {
    /// Run the same statements but return the single fresh builder selected by the caller.
    pub fn projected_query(&self, key: &str) -> Option<Self> {
        let Stmt::Return(_, mark) = self.body.last()? else {
            return None;
        };
        let (field, name) = project(self, mark.origin)?;
        if field != key {
            return None;
        }
        let mut program = self.clone();
        *program.body.last_mut()? = Stmt::Return(Some(Expr::Ident(name.to_owned())), *mark);
        Some(program)
    }
}

pub(super) fn project(program: &Program, start: u32) -> Option<(String, &str)> {
    let (last, body) = program.body.split_last()?;
    let Stmt::Return(Some(Expr::Object(entries)), mark) = last else {
        return None;
    };
    if mark.origin != start
        || !program
            .params
            .iter()
            .all(|p| p.scalar && matches!(p.default, None | Some(Expr::Bool(_))))
    {
        return None;
    }
    let mut builder = None;
    for stmt in body {
        match stmt {
            Stmt::Let(name, init) if fresh(init) => {
                if builder.replace(name).is_some() {
                    return None;
                }
            }
            Stmt::Let(_, _) if builder.is_none() => {}
            Stmt::Expr(Expr::Append(_, _, _)) => {}
            _ => return None,
        }
    }
    let name = builder?;
    let mut field = None;
    let mut keys = crate::fx::FxHashSet::default();
    for entry in entries {
        let Entry::Prop(key, value) = entry else {
            return None;
        };
        if key == "__proto__" || !keys.insert(key) {
            return None;
        }
        match value {
            Expr::Ident(id) if id == name => {
                if field.replace(key.clone()).is_some() {
                    return None;
                }
            }
            Expr::Ident(_) | Expr::Number(_) | Expr::Bool(_) => {}
            _ => return None,
        }
    }
    Some((field?, name))
}

fn fresh(mut expr: &Expr) -> bool {
    while let Expr::Append(base, _, _) = expr {
        expr = base;
    }
    matches!(expr, Expr::Sql(..))
}

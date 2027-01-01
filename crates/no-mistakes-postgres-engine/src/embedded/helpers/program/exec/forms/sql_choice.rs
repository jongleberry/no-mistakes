//! Unknown predicates are useful only when both arms supply SQL. A failed
//! call elsewhere may have mutated a builder and must still end that run.
use super::{Expr, Machine, Path, Val};

impl Machine<'_> {
    pub(super) fn sql_choice(
        &mut self,
        test: &Expr,
        yes: &Expr,
        no: &Expr,
        path: Path,
    ) -> Option<Vec<(Path, bool)>> {
        let Expr::Call(name, args, _) = test else {
            return self.test(test, path);
        };
        let scalar = matches!(args.as_slice(), [Expr::Ident(arg)]
            if matches!(path.lookup(arg), Some(Val::Scalar | Val::Typed(_) | Val::Str(_))));
        if !scalar || path.lookup(name).is_some() || !tagged(yes) || !tagged(no) {
            return self.test(test, path);
        }
        // Nested declarations make the program opaque before it can run.
        // The callee has no local binding and receives only a primitive.
        Some(
            self.test(test, path.clone())
                .unwrap_or_else(|| self.settle(test, path, &Val::Plain)),
        )
    }
}

fn tagged(expr: &Expr) -> bool {
    match expr {
        Expr::Sql(..) => true,
        Expr::Cond(_, yes, no) => tagged(yes) && tagged(no),
        _ => false,
    }
}

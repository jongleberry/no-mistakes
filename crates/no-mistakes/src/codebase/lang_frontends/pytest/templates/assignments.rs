use super::Loader;
use ruff_python_ast::Expr;

fn sequence(expr: &Expr) -> Option<&[Expr]> {
    match expr {
        Expr::Tuple(tuple) => Some(&tuple.elts),
        Expr::List(list) => Some(&list.elts),
        _ => None,
    }
}

fn pairs<'a>(target: &'a Expr, value: &'a Expr, out: &mut Vec<(&'a Expr, &'a Expr)>) {
    if let Some(targets) = sequence(target) {
        if let Some(values) = sequence(value).filter(|items| items.len() == targets.len()) {
            for (target, item) in targets.iter().zip(values) {
                pairs(target, item, out);
            }
        } else {
            for target in targets {
                pairs(target, value, out);
            }
        }
    } else if let Expr::Starred(star) = target {
        pairs(&star.value, value, out);
    } else {
        out.push((target, value));
    }
}

impl Loader<'_> {
    pub(super) fn bind_iteration(&mut self, target: &Expr, iter: &Expr) {
        let values = sequence(iter).unwrap_or_else(|| std::slice::from_ref(iter));
        let initial = self.scope.clone();
        let mut merged = super::Bindings::default();
        for value in values {
            self.scope = initial.clone();
            self.assign(std::slice::from_ref(target), value);
            merged.merge(self.scope.clone());
        }
        if !values.is_empty() {
            self.scope = merged;
        }
    }

    pub(super) fn assign(&mut self, targets: &[Expr], value: &Expr) {
        // Evaluate every right-hand side before binding any targets, including swaps.
        let mut assignments = Vec::new();
        for target in targets {
            pairs(target, value, &mut assignments);
        }
        let bindings = assignments
            .into_iter()
            .map(|(target, value)| (target, self.paths_for(value)))
            .collect::<Vec<_>>();
        for (target, paths) in bindings {
            self.bind(target, paths);
        }
    }
}

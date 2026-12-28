use super::super::{Expr, Stmt};
use super::val::{Path, Val};
use super::{Machine, MAX_EMBEDDED_SQL_VARIANTS};

impl Machine<'_> {
    /// `for (const name of iterable) body`, unrolled once per element. Only
    /// an array of known elements (at most [`MAX_EMBEDDED_SQL_VARIANTS`]) is
    /// followed; anything else could iterate an unbounded number of times.
    pub(super) fn for_of(
        &mut self,
        name: &str,
        iterable: &Expr,
        body: &[Stmt],
        path: Path,
    ) -> Option<Vec<Path>> {
        let mut out = Vec::new();
        for (path, value) in self.eval(iterable, path)? {
            let Val::Arr(elements) = value else {
                return None;
            };
            if crate::embedded::forms_limit::over(elements.len(), MAX_EMBEDDED_SQL_VARIANTS) {
                return None;
            }
            let mut paths = vec![path];
            for element in elements.iter() {
                let mut next = Vec::new();
                for mut path in paths {
                    if path.returned.is_some() {
                        next.push(path);
                        continue;
                    }
                    path.push_scope();
                    path.bind(name, element.clone());
                    for mut done in self.block(body, vec![path])? {
                        done.pop_scope();
                        next.push(done);
                    }
                }
                if crate::embedded::forms_limit::over(next.len(), MAX_EMBEDDED_SQL_VARIANTS) {
                    return None;
                }
                paths = next;
            }
            out.extend(paths);
        }
        (!crate::embedded::forms_limit::over(out.len(), MAX_EMBEDDED_SQL_VARIANTS)).then_some(out)
    }
}

/// Keep every feasible length, including zero. Reuse ordinary loop execution
/// so each append must resolve and later statements see the complete builder.
pub(super) fn bounded_arrays(path: Path, name: &str, max: usize) -> Option<Vec<Path>> {
    match path.lookup(name)? {
        Val::Arr(items) if items.len() <= max => return Some(vec![path]),
        Val::Arr(_) => return Some(Vec::new()),
        Val::ScalarArray => {}
        _ => return None,
    }
    if crate::embedded::forms_limit::over(max.saturating_add(1), MAX_EMBEDDED_SQL_VARIANTS) {
        return None;
    }
    // A prior test of this parameter's length may already have ruled out
    // empty or nonempty arrays. Only materialize lengths on this path.
    let nonempty = path.decision(&super::ops::member_key(name, "length"));
    Some(
        (0..=max)
            .filter(|&len| nonempty.is_none_or(|known| known == (len != 0)))
            .map(|len| {
                let mut branch = path.clone();
                branch.bind(name, Val::Arr(vec![Val::Scalar; len].into()));
                branch
            })
            .collect(),
    )
}

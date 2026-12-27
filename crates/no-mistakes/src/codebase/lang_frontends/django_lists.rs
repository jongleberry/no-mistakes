//! Named lists inside include() remain live after publication. Resolve them
//! after the module body, retaining object identity across reassignments.
use super::{Expr, Reader, Urls};
use ruff_python_ast::visitor::{walk_expr, Visitor};
use std::collections::BTreeSet;

// The matcher can preserve one capture with literal text on either side.
// A custom converter can span slashes or enforce an unknown constraint.
pub(super) fn unsupported_segment(segment: &str) -> bool {
    let Some((prefix, capture)) = segment.split_once('<') else {
        return false;
    };
    let Some((parameter, suffix)) = capture.split_once('>') else {
        return true;
    };
    if prefix.is_empty() && suffix.is_empty() {
        return false;
    }
    suffix.contains('<')
        || parameter
            .split_once(':')
            .is_some_and(|(kind, _)| !matches!(kind, "int" | "str" | "slug" | "path" | "uuid"))
}

impl<'a> Reader<'a> {
    // Registrations belong to the constructor site. Rebinding one name
    // must neither clear the other aliases nor leak into a new router.
    pub(super) fn bind_router(&mut self, key: &'a str, value: &Expr) {
        let id = match value {
            Expr::Name(n) => self.routers.get(n.id.as_str()).copied(),
            Expr::Call(call)
                if matches!(
                    super::name(&call.func),
                    Some("DefaultRouter" | "SimpleRouter")
                ) =>
            {
                let id = self.identities[key];
                self.registrations.entry(id).or_default();
                Some(id)
            }
            _ => None,
        };
        self.routers.remove(key);
        if let Some(id) = id {
            self.routers.insert(key, id);
        }
    }

    pub(super) fn assigned_calls(&mut self, value: &Expr) {
        struct Calls<'a, 'b>(&'a mut Reader<'b>);
        impl<'ast> Visitor<'ast> for Calls<'_, '_> {
            fn visit_expr(&mut self, expr: &'ast Expr) {
                if let Expr::Call(call) = expr {
                    self.0.check_arguments(call);
                }
                walk_expr(self, expr);
            }
        }
        Calls(self).visit_expr(value);
    }
}

impl Reader<'_> {
    // Keep a possible mutation with its list. It reaches the report only
    // when that object is used to build the published URL configuration.
    pub(super) fn uncertain(&mut self, expr: &Expr, site: &impl super::Ranged) {
        match expr {
            Expr::Call(call) => self.check_arguments(call),
            Expr::Name(id) => self.mutate(id.id.as_str(), None, site),
            Expr::Starred(s) => self.uncertain(&s.value, site),
            Expr::List(l) => l.elts.iter().for_each(|e| self.uncertain(e, site)),
            Expr::Tuple(t) => t.elts.iter().for_each(|e| self.uncertain(e, site)),
            Expr::Dict(d) => d
                .items
                .iter()
                .for_each(|item| self.uncertain(&item.value, site)),
            _ => {}
        }
    }

    pub(super) fn check_arguments(&mut self, call: &super::ExprCall) {
        if matches!(
            super::name(&call.func),
            Some("format_suffix_patterns" | "i18n_patterns" | "include" | "path" | "re_path")
        ) {
            return;
        }
        for arg in call
            .arguments
            .args
            .iter()
            .chain(call.arguments.keywords.iter().map(|kw| &kw.value))
        {
            self.uncertain(arg, call);
        }
    }

    pub(super) fn hold(&mut self, target: &Expr, prefix: &str) -> bool {
        let Expr::Name(name) = target else {
            return false;
        };
        let key = name.id.as_str();
        let Some((&id, list)) = self.identities.get(key).zip(self.lists.get(key)) else {
            return false;
        };
        self.held.entry(id).or_insert_with(|| list.clone());
        self.result
            .live
            .push((prefix.to_owned(), id, self.line(target)));
        true
    }

    pub(super) fn expand(&mut self) {
        let mut pending: Vec<_> = self
            .result
            .live
            .drain(..)
            .map(|item| (item, BTreeSet::new()))
            .collect();
        while let Some(((prefix, id, line), mut seen)) = pending.pop() {
            if !seen.insert(id) {
                self.result
                    .gaps
                    .push((line, "Unresolved cyclic Django include".into()));
                continue;
            }
            self.result.append(&self.held[&id], &prefix);
            pending.extend(self.result.live.drain(..).map(|item| (item, seen.clone())));
        }
    }
}

impl Urls {
    pub(super) fn append(&mut self, list: &Self, prefix: &str) {
        self.routes
            .extend(list.routes.iter().cloned().map(|mut route| {
                route.path.insert_str(0, prefix);
                route
            }));
        self.includes
            .extend(list.includes.iter().map(|(path, module, line)| {
                (
                    path.as_ref().map(|p| format!("{prefix}{p}")),
                    module.clone(),
                    *line,
                )
            }));
        self.live.extend(
            list.live
                .iter()
                .map(|(path, id, line)| (format!("{prefix}{path}"), *id, *line)),
        );
        self.gaps.extend(list.gaps.iter().cloned());
    }
}

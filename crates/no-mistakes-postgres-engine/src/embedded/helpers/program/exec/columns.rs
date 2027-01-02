//! A list of known strings, formatted and joined by a helper.
use super::super::{Columns, Expr, Mark};
use super::val::{Path, Text, Val};
use super::{Machine, MAX_EMBEDDED_SQL_VARIANTS};
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;

/// The bounds of a join the walk reads.
const MAX_ITEMS: usize = 64;
const MAX_BYTES: usize = 4096;

type Forks = Vec<(Path, Val)>;

impl Machine<'_> {
    /// The recorded text of a constant join, or the text this call's arguments
    /// give the list. `None` when an element is not known.
    pub(super) fn eval_join(
        &mut self,
        mark: Mark,
        end: u32,
        columns: Option<&Columns>,
        path: Path,
    ) -> Option<Forks> {
        if let Some(text) = self.joins.get(&(mark.origin, end)) {
            let text = text.clone();
            return Some(vec![(path, self.joined(text, mark))]);
        }
        let columns = columns?;
        let mut out = Vec::new();
        for (path, mut list) in self.eval(&columns.list, path)? {
            self.name_list(&columns.list, &mut list, &path);
            let Val::Arr(items) = list else { return None };
            if items.len() > MAX_ITEMS {
                return None;
            }
            for (path, texts) in self.format_items(&items, columns.map.as_ref(), path)? {
                let text = texts.join(&columns.separator);
                if text.len() > MAX_BYTES {
                    return None;
                }
                let prov = self.plain_text(&text, mark)?;
                let value = Val::Str(Text {
                    value: text,
                    prov: Some(prov),
                });
                out.push((path, value));
            }
        }
        Some(out)
    }

    fn joined(&self, text: String, mark: Mark) -> Val {
        let prov = RecoveredSql {
            positions: crate::embedded::source_positions::pinned(&text, mark.line, self.stamp),
            origins: vec![mark.origin; text.len()],
            sql: text.clone(),
            line: mark.line,
            invocations: Default::default(),
        };
        Val::Str(Text {
            value: text,
            prov: Some(prov),
        })
    }

    fn format_items(
        &mut self,
        items: &[Val],
        map: Option<&(String, Expr)>,
        path: Path,
    ) -> Option<Vec<(Path, Vec<String>)>> {
        let mut states = vec![(path, Vec::with_capacity(items.len()))];
        for item in items {
            let Val::Str(text) = item else { return None };
            let mut next = Vec::new();
            for (mut path, mut done) in states {
                let Some((name, body)) = map else {
                    done.push(text.value.clone());
                    next.push((path, done));
                    continue;
                };
                path.push_scope();
                path.bind(name, item.clone());
                if !known_inputs(body, &path) {
                    return None;
                }
                for (mut path, value) in self.eval(body, path)? {
                    path.pop_scope();
                    let Val::Str(text) = value else { return None };
                    let mut done = done.clone();
                    done.push(text.value);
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

    /// A name the helper does not bind is the module's. A closed list of that
    /// name is its elements. A parameter or local of that name can also be
    /// [`Val::Free`], and it is not the module's list.
    pub(super) fn name_list(&self, expr: &Expr, value: &mut Val, path: &Path) {
        let (Expr::Ident(name), Val::Free) = (expr, &*value) else {
            return;
        };
        if path.lookup(name).is_some() {
            return;
        }
        if let Some(items) = self.lists.get(name) {
            let text = |item: &String| {
                Val::Str(Text {
                    value: item.clone(),
                    prov: None,
                })
            };
            *value = Val::Arr(items.iter().map(text).collect());
        }
    }
}

// An indirect formatter must only receive literal strings, even when
// its helper body ignores an argument or passes it to another helper.
fn known_inputs(body: &Expr, path: &Path) -> bool {
    let Expr::Call(_, args, _) = body else {
        return true;
    };
    args.iter().all(|arg| match arg {
        Expr::Ident(id) => matches!(path.lookup(id), Some(Val::Str(_))),
        _ => true, // Lowering only admits string literals beside identifiers.
    })
}

#[cfg(test)]
#[path = "columns_tests.rs"]
mod tests;

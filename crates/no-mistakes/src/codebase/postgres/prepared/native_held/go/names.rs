//! Gives every use of a Go name the variable that is in scope there.
use super::super::model::{StmtIr, SCOPED};
use super::paths::ident_target;
use super::GoCtx;
use std::collections::BTreeMap;
use std::rc::Rc;
use tree_sitter::Node;

type Body = Rc<[StmtIr]>;

/// The variable that each hidden name stands for.
type Names = BTreeMap<String, String>;

/// Starts the declaration of `name` at `node`, and returns the name of the new variable.
/// `keeps_pools` is for a `range` variable and a declaration without a value.
pub(super) fn hide(name: &str, node: Node<'_>, keeps_pools: bool, out: &mut Vec<StmtIr>) -> String {
    let binding = format!("{name}{SCOPED}{}", node.start_byte());
    out.push(StmtIr::Hide {
        binding: binding.clone(),
        outer: Some(name.to_owned()),
        keeps_pools,
    });
    binding
}

/// Declares variables whose type the statement at `node` does not show.
pub(super) fn hide_all(
    names: impl IntoIterator<Item = String>,
    node: Node<'_>,
    keeps_pools: bool,
    out: &mut Vec<StmtIr>,
) {
    for name in names {
        let binding = hide(&name, node, keeps_pools, out);
        out.push(StmtIr::Declare {
            binding,
            source: None,
        });
    }
}

/// The variable of `switch value := input.(type)`.
pub(super) fn switch_alias(node: Node<'_>, ctx: &GoCtx<'_>) -> Option<String> {
    ident_target(node.child_by_field_name("alias")?.named_child(0)?, ctx)
}

/// Resolves the names in a function or in package variables. A variable ends with the list of
/// statements that declares it.
pub(super) fn resolve(body: &mut [StmtIr]) {
    Resolver::default().list(body, Names::new(), None);
}

#[derive(Default)]
struct Resolver {
    /// The deferred bodies by address, before and after. `fallthrough` repeats one in two arms,
    /// which must stay the same body.
    deferred: BTreeMap<*const StmtIr, (Body, Body)>,
}

impl Resolver {
    /// `outermost` holds the names of the function around a nested list.
    fn list(&mut self, stmts: &mut [StmtIr], mut names: Names, outermost: Option<&Names>) {
        for stmt in stmts {
            for name in used_names(stmt) {
                rename(name, &names);
            }
            match stmt {
                StmtIr::Declare { binding, .. } => {
                    if let Some((name, _)) = binding.split_once(SCOPED) {
                        names.insert(name.to_owned(), binding.clone());
                    }
                }
                StmtIr::ReturnsNil { names: nil } => {
                    let visible = outermost.unwrap_or(&names);
                    let resolved = std::mem::take(nil).into_iter().map(|mut name| {
                        rename(&mut name, visible);
                        name
                    });
                    *nil = resolved.collect();
                }
                StmtIr::Defer { body } => {
                    let key = body.as_ptr();
                    if !self.deferred.contains_key(&key) {
                        let mut stmts = body.to_vec();
                        self.list(&mut stmts, names.clone(), None);
                        self.deferred.insert(key, (Rc::clone(body), stmts.into()));
                    }
                    *body = Rc::clone(&self.deferred[&key].1);
                }
                StmtIr::Block {
                    body, runs_defers, ..
                } => {
                    let outermost = (!*runs_defers).then(|| outermost.unwrap_or(&names));
                    self.list(body, names.clone(), outermost);
                }
                StmtIr::Loop { body } => {
                    self.list(body, names.clone(), Some(outermost.unwrap_or(&names)));
                }
                StmtIr::Branch { arms, .. } => {
                    for arm in arms {
                        self.list(arm, names.clone(), Some(outermost.unwrap_or(&names)));
                    }
                }
                _ => {}
            }
        }
    }
}

fn rename(path: &mut String, names: &Names) {
    let end = path.find('.').unwrap_or(path.len());
    if let Some(variable) = names.get(&path[..end]) {
        path.replace_range(..end, variable);
    }
}

/// The names in a statement, without those in its nested statements.
fn used_names(stmt: &mut StmtIr) -> Vec<&mut String> {
    match stmt {
        StmtIr::NewPool { binding }
        | StmtIr::OpaquePool { binding }
        | StmtIr::GoBeginReceiver { binding, .. }
        | StmtIr::NonPool { binding }
        | StmtIr::Clobber { binding } => vec![binding],
        StmtIr::Copy { binding, source } => vec![binding, source],
        StmtIr::Hide { outer: name, .. } | StmtIr::Declare { source: name, .. } => {
            name.iter_mut().collect()
        }
        StmtIr::Acquire { pool, binding, .. } => {
            std::iter::once(pool).chain(binding.as_mut()).collect()
        }
        StmtIr::PoolQuery { pool: name, .. }
        | StmtIr::Release { handle: name, .. }
        | StmtIr::Absent { handle: name }
        | StmtIr::MaybeAbsent { handle: name }
        | StmtIr::Escaped { handle: name } => vec![name],
        StmtIr::Call(call) => call
            .local_name
            .iter_mut()
            .chain(call.arg_names.iter_mut().flatten())
            .collect(),
        StmtIr::Handoff { args } => args.iter_mut().collect(),
        _ => Vec::new(),
    }
}

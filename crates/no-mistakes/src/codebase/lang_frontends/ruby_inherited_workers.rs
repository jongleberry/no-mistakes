use super::{qualified, resolve_nesting, Ancestor, App, Reads};
use crate::codebase::lang_frontends::facts::LangFactMap;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// A Sidekiq job serializes the class receiving perform_async, even when
/// the class inherited both the enqueue method and perform from its parent.
pub(super) fn inherited(
    facts: &LangFactMap,
    reads: &[(PathBuf, Reads)],
    index: &BTreeMap<&Option<String>, App<'_>>,
) -> Vec<(PathBuf, String)> {
    let mut children = BTreeMap::<_, Vec<_>>::new();
    let mut pending = Vec::new();
    for (path, info) in reads {
        let file = &facts.files[path];
        let package = &file.package;
        let Some(app) = index.get(package) else {
            continue;
        };
        for parent in &info.parents {
            let mut scope = resolve_nesting(app, &parent.scope);
            match parent.kind {
                Ancestor::Included
                    if !parent.conditional
                        && parent.receiver.is_none()
                        && matches!(
                            parent.base.as_str(),
                            "Sidekiq::Worker" | "Sidekiq::Job" | "Sidekiq::IterableJob"
                        ) =>
                {
                    if let Some(owner) = scope
                        .last()
                        .filter(|name| file.queue_workers.contains(name))
                    {
                        pending.push((package, owner.clone()));
                    }
                }
                Ancestor::Superclass => {
                    if let Some(owner) = scope.pop() {
                        let base = qualified(app, &scope, &parent.base);
                        children
                            .entry((package, base))
                            .or_default()
                            .push((path, owner));
                    }
                }
                _ => {}
            }
        }
    }
    let mut workers = Vec::new();
    // Each class expands once, even in a cycle, because we consume its entry.
    while let Some((package, name)) = pending.pop() {
        for (path, child) in children.remove(&(package, name)).unwrap_or_default() {
            workers.push((path.clone(), child.clone()));
            pending.push((package, child));
        }
    }
    workers
}

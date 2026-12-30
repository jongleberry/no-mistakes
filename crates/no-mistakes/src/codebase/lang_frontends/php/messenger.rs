use super::super::facts::{HandlerTarget, LangFactMap, MessengerMethod, MessengerType};
use super::imports::Declarations;
use std::collections::{BTreeMap, BTreeSet};

// Resolve on the consuming class so a trait or base outside the worker glob
// still contributes its signature, without registering an unused trait.
pub(super) fn link(facts: &mut LangFactMap, declarations: &Declarations) {
    let mut workers = Vec::new();
    for file in facts.files.values() {
        let Some(names) = &file.php_names else {
            continue;
        };
        let mut messages = BTreeSet::new();
        let mut unknown = BTreeSet::new();
        for ty in names.messenger.values().filter(|ty| !ty.is_trait) {
            let (methods, incomplete) =
                effective_methods_incomplete(ty, facts, declarations, &file.package);
            let mut registered = false;
            for target in ty
                .registrations
                .iter()
                .chain(methods.values().flat_map(|m| &m.registrations))
            {
                registered = true;
                match target {
                    HandlerTarget::Message(name) => {
                        messages.insert(name.clone());
                    }
                    HandlerTarget::Method(name) => {
                        if let Some(method) = methods.get(name.as_str()) {
                            if method.messages.is_empty() {
                                unknown.insert(ty.line);
                            }
                            messages.extend(method.messages.iter().cloned());
                        } else if incomplete {
                            // An unavailable base or trait may supply the selected method.
                            unknown.insert(ty.line);
                        }
                    }
                    HandlerTarget::Unknown => {
                        unknown.insert(ty.line);
                    }
                }
            }
            if !registered {
                if let Some(method) = methods.get("__invoke") {
                    messages.extend(method.messages.iter().cloned());
                }
            }
        }
        if !messages.is_empty() || !unknown.is_empty() {
            workers.push((file.path.clone(), messages, unknown));
        }
    }
    for (path, messages, unknown) in workers {
        if let Some(file) = facts.files.get_mut(&path) {
            file.queue_workers.extend(messages);
            if let Some(names) = &mut file.php_names {
                names.unknown_handlers = unknown;
            }
        }
    }
}

fn effective_methods_incomplete<'a>(
    ty: &'a MessengerType,
    facts: &'a LangFactMap,
    declarations: &Declarations,
    package: &Option<String>,
) -> (BTreeMap<&'a str, &'a MessengerMethod>, bool) {
    let (methods, missing) = effective_methods_missing(ty, facts, declarations, package);
    (methods, !missing.is_empty())
}

pub(super) fn effective_methods_missing<'a>(
    ty: &'a MessengerType,
    facts: &'a LangFactMap,
    declarations: &Declarations,
    package: &Option<String>,
) -> (BTreeMap<&'a str, &'a MessengerMethod>, BTreeSet<String>) {
    let lookup = |name: &str| {
        let (_, path) = declarations
            .get(name)?
            .iter()
            .find(|(candidate, _)| candidate == package)?;
        facts
            .files
            .get(path)?
            .php_names
            .as_ref()?
            .messenger
            .get(name)
    };
    let mut missing = BTreeSet::new();
    let methods = methods(ty, &lookup, &mut BTreeSet::new(), &mut missing);
    (methods, missing)
}

// PHP gives a class's own methods precedence over traits, then the parent.
// Guard against cyclic uses in incomplete source trees.
fn methods<'a>(
    ty: &'a MessengerType,
    lookup: &impl Fn(&str) -> Option<&'a MessengerType>,
    visiting: &mut BTreeSet<*const MessengerType>,
    missing: &mut BTreeSet<String>,
) -> BTreeMap<&'a str, &'a MessengerMethod> {
    let mut result = BTreeMap::new();
    if !visiting.insert(std::ptr::from_ref(ty)) {
        return result;
    }
    if let Some(name) = ty.parent.as_deref() {
        if let Some(parent) = lookup(name) {
            result = methods(parent, lookup, visiting, missing);
        } else {
            missing.insert(name.to_owned());
        }
    }
    let mut selected = BTreeMap::new();
    for name in &ty.traits {
        if let Some(used) = lookup(name) {
            let supplied = methods(used, lookup, visiting, missing);
            for (alias, (owner, original)) in &ty.aliases {
                if owner.as_ref().is_none_or(|owner| owner == name) {
                    if let Some(method) = supplied.get(original.as_str()) {
                        selected.insert(alias.as_str(), *method);
                    }
                }
            }
            result.extend(supplied);
        } else {
            missing.insert(name.clone());
        }
    }
    result.extend(selected);
    result.extend(
        ty.methods
            .iter()
            .map(|(name, method)| (name.as_str(), method)),
    );
    visiting.remove(&std::ptr::from_ref(ty));
    result
}

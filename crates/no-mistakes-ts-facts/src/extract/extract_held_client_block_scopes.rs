use super::extract_held_client::HeldClientCheckout;
use super::extract_held_client_hold::Hold;
use crate::fx::{FxHashMap, FxHashSet};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Slot {
    checkout: usize,
    hidden: bool,
    index: usize,
}

#[derive(Default)]
pub(super) struct Bindings(FxHashMap<Slot, Option<usize>>);

#[derive(Default)]
pub(super) struct PendingScopes(FxHashMap<usize, Vec<Slot>>);

type Hidden = FxHashSet<(u32, String)>;

// A name already hidden on entry belongs to an enclosing lexical scope.
pub(super) fn inherited_hidden(active: &[Hold]) -> Hidden {
    active
        .iter()
        .flat_map(|hold| {
            hold.hidden
                .iter()
                .map(|name| (hold.connect_call_start, name.clone()))
        })
        .collect()
}

fn slots(checkout: usize, hold: &HeldClientCheckout) -> impl Iterator<Item = (Slot, &String)> {
    [(false, &hold.client_names), (true, &hold.hidden_names)]
        .into_iter()
        .flat_map(move |(hidden, names)| {
            names.iter().enumerate().map(move |(index, name)| {
                (
                    Slot {
                        checkout,
                        hidden,
                        index,
                    },
                    name,
                )
            })
        })
}

impl Bindings {
    // Unwind innermost first. A declaration owns all writes to its name in
    // this list except those already attributed to a narrower declaration.
    // Non-list scopes (switch and loop heads) deliberately stay unresolved.
    pub(super) fn record(
        &mut self,
        key: Option<usize>,
        locals: &[&str],
        before: usize,
        emitted: &[HeldClientCheckout],
        inherited: &Hidden,
    ) {
        let names: FxHashSet<_> = locals.iter().copied().collect();
        for (i, hold) in emitted.iter().enumerate() {
            for (slot, name) in slots(before + i, hold) {
                if names.contains(name.as_str())
                    && !(slot.hidden
                        && inherited.contains(&(hold.connect_call_start, name.clone())))
                {
                    self.0.entry(slot).or_insert(key);
                }
            }
        }
    }
}

impl PendingScopes {
    pub(super) fn index(
        &mut self,
        root: usize,
        before: usize,
        emitted: &mut [HeldClientCheckout],
        bindings: Bindings,
        resolved: &FxHashMap<String, Option<usize>>,
    ) {
        for (i, hold) in emitted.iter_mut().enumerate() {
            let mut scopes: Vec<_> = slots(before + i, hold)
                .map(
                    |(slot, name)| match bindings.0.get(&slot).copied().unwrap_or(Some(root)) {
                        Some(key) if key == root => resolved[name],
                        Some(key) => {
                            self.0.entry(key).or_default().push(slot);
                            None
                        }
                        None => None,
                    },
                )
                .collect();
            hold.hidden_scopes = scopes.split_off(hold.client_names.len());
            hold.client_scopes = scopes;
        }
    }

    pub(super) fn resolve(
        &mut self,
        key: usize,
        scope: usize,
        checkouts: &mut [HeldClientCheckout],
    ) {
        for slot in self.0.remove(&key).into_iter().flatten() {
            let hold = &mut checkouts[slot.checkout];
            let scopes = if slot.hidden {
                &mut hold.hidden_scopes
            } else {
                &mut hold.client_scopes
            };
            scopes[slot.index] = Some(scope);
        }
    }
}

pub(super) fn outer_scopes(
    collector: &super::ImportCollector,
    before: usize,
) -> FxHashMap<String, Option<usize>> {
    let mut resolved: FxHashMap<String, Option<usize>> = FxHashMap::default();
    for name in collector.value_flow.held_client.checkouts[before..]
        .iter()
        .flat_map(|checkout| checkout.client_names.iter().chain(&checkout.hidden_names))
    {
        resolved
            .entry(name.clone())
            .or_insert_with(|| collector.callee_binding_scope(name));
    }
    resolved
}

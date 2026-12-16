use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Clone, Copy)]
pub(crate) enum Binding {
    Call(usize),
    Token(usize),
    Subset(usize),
}

#[derive(Default)]
pub(crate) struct Response {
    pub items: bool,
    pub token: bool,
    pub returned: bool,
    pub unprocessed: bool,
    pub subset: FxHashSet<String>,
    pub requests: Vec<Option<String>>,
    pub take: bool,
    pub fixed_request: bool,
    pub cursor: Option<String>,
    pub next: FxHashSet<String>,
}

#[derive(Default)]
pub(crate) struct Loop {
    pub bounded: bool,
    pub writes: FxHashSet<String>,
    pub retry: bool,
    pub backoff: bool,
}

/// The call position identifies a response even when adjacent sends share a line.
/// Loop facts are keyed separately so a deferred paginator uses its consumer's bounds.
#[derive(Default)]
pub(crate) struct FlowIndex {
    pub calls: FxHashMap<usize, Response>,
    pub loops: FxHashMap<usize, Loop>,
    pub current: Option<usize>,
    pub scopes: Vec<FxHashMap<String, Option<Binding>>>,
}

impl FlowIndex {
    pub fn push(&mut self) {
        self.scopes.push(FxHashMap::default());
    }

    pub fn pop(&mut self) {
        self.scopes.pop();
    }

    pub fn bind_value(&mut self, name: String, binding: Option<Binding>) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name, binding);
        }
    }

    pub fn response(&mut self, name: &str) -> Option<&mut Response> {
        let Binding::Call(key) = self.binding(name)? else {
            return None;
        };
        Some(self.calls.entry(key).or_default())
    }

    pub fn binding(&self, name: &str) -> Option<Binding> {
        *self.scopes.iter().rev().find_map(|scope| scope.get(name))?
    }

    pub fn field(&self, name: &str, field: &str) -> Option<Binding> {
        let Binding::Call(key) = self.binding(name)? else {
            return None;
        };
        Binding::field(key, field)
    }

    pub fn copy_field(&mut self, target: &str, value: Binding) {
        match value {
            Binding::Token(key) => {
                self.calls
                    .entry(key)
                    .or_default()
                    .next
                    .insert(target.to_string());
            }
            Binding::Subset(key) => {
                self.calls
                    .entry(key)
                    .or_default()
                    .subset
                    .insert(target.to_string());
            }
            Binding::Call(_) => {}
        }
    }

    pub fn active(&mut self) -> Option<&mut Loop> {
        Some(self.loops.entry(self.current?).or_default())
    }

    pub fn observe(&mut self, name: &str, field: &str) {
        if let Some(response) = self.response(name) {
            response.observe(field);
        }
    }

    pub fn write(&mut self, name: &str) {
        if let Some(scope) = self.active() {
            scope.writes.insert(name.to_string());
        }
    }
}

impl Response {
    pub fn subset_retry(&self) -> bool {
        matches!(self.requests.as_slice(), [Some(id)] if self.subset.contains(id))
    }

    pub fn unchanged(&self, scope: &Loop) -> bool {
        self.fixed_request
            || (!self.requests.is_empty()
                && self
                    .requests
                    .iter()
                    .all(|item| item.as_ref().is_some_and(|id| !scope.writes.contains(id))))
    }

    pub fn observe(&mut self, field: &str) {
        match field {
            "Items" | "items" => self.items = true,
            "LastEvaluatedKey" | "last_evaluated_key" => self.token = true,
            "UnprocessedKeys" | "UnprocessedItems" | "unprocessed_keys" | "unprocessed_items" => {
                self.unprocessed = true
            }
            _ => {}
        }
    }
}

impl Binding {
    pub fn field(key: usize, field: &str) -> Option<Self> {
        match field {
            "last_evaluated_key" | "LastEvaluatedKey" => Some(Self::Token(key)),
            "unprocessed_items" | "unprocessed_keys" | "UnprocessedItems" | "UnprocessedKeys" => {
                Some(Self::Subset(key))
            }
            _ => None,
        }
    }
}

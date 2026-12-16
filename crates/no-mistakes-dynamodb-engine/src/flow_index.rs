use rustc_hash::FxHashMap;

#[derive(Default)]
pub(crate) struct Response {
    pub items: bool,
    pub token: bool,
    pub returned: bool,
    pub unprocessed: bool,
    pub subset: Option<String>,
    pub requests: Vec<Option<String>>,
    pub take: bool,
    pub fixed_request: bool,
    pub cursor: Option<String>,
    pub next: Option<String>,
}

#[derive(Default)]
pub(crate) struct Loop {
    pub bounded: bool,
    pub writes: rustc_hash::FxHashSet<String>,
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
    pub scopes: Vec<FxHashMap<String, Option<usize>>>,
}

impl FlowIndex {
    pub fn push(&mut self) {
        self.scopes.push(FxHashMap::default());
    }

    pub fn pop(&mut self) {
        self.scopes.pop();
    }

    pub fn bind(&mut self, name: String, call: Option<usize>) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name, call);
        }
    }

    pub fn response(&mut self, name: &str) -> Option<&mut Response> {
        let key = self.scopes.iter().rev().find_map(|scope| scope.get(name))?;
        Some(self.calls.entry((*key)?).or_default())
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
        self.subset.is_some() && self.requests.as_slice() == [self.subset.clone()]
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

mod fields;
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Clone, Copy)]
pub(crate) enum Binding {
    Call(usize),
    PropertyKey(u8),
    Token(usize),
    Subset(usize),
}

// An inner pattern with the same spelling must not mutate the outer request.
pub(crate) type Request = (String, Option<usize>);

#[derive(Default)]
pub(crate) struct Response {
    pub items: bool,
    pub token: bool,
    pub returned: bool,
    pub loss: fields::Loss,
    pub unprocessed: bool,
    pub requests: Vec<Option<Request>>,
    pub take: bool,
    pub fixed_request: bool,
    pub cursor: Option<Request>,
}

#[derive(Default)]
pub(crate) struct Loop {
    pub copies: FxHashMap<Request, Binding>,
    pub overwritten: FxHashSet<(usize, Request)>,
    pub first_continue: Option<usize>,
    pub bounded: bool,
    pub writes: FxHashMap<Request, usize>,
    pub retry: bool,
    pub backoff: bool,
}

struct ExitFrame {
    destination: usize,
    copies: FxHashMap<Request, Binding>,
}

/// The call position identifies a response even when adjacent sends share a line.
/// Loop facts are keyed separately so a deferred paginator uses its consumer's bounds.
#[derive(Default)]
pub(crate) struct FlowIndex {
    pub function_base: usize,
    pub mutations: FxHashMap<usize, fields::Fields>,
    pub setters: FxHashMap<usize, Request>,
    pub timers: crate::ts::delay::Timers,
    pub calls: FxHashMap<usize, Response>,
    pub loops: FxHashMap<usize, Loop>,
    pub current: Option<usize>,
    pub labels: Vec<(String, usize)>,
    pending: Vec<ExitFrame>,
    pub switch_loop: Option<usize>,
    declarations: Vec<FxHashMap<String, usize>>,
    pub scopes: Vec<FxHashMap<String, Option<Binding>>>,
}

impl FlowIndex {
    pub fn push(&mut self) {
        self.declarations.push(FxHashMap::default());
        self.scopes.push(FxHashMap::default());
    }

    pub fn pop(&mut self) {
        self.declarations.pop();
        self.scopes.pop();
    }

    pub fn declare(&mut self, name: &str, position: usize) {
        if let Some(scope) = self.declarations.last_mut() {
            scope.insert(name.to_string(), position);
        }
        self.write(name);
    }

    pub fn request(&self, name: &str) -> Request {
        let position = self
            .declarations
            .iter()
            .rev()
            .find_map(|scope| scope.get(name))
            .copied();
        (name.to_string(), position)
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
        let local = &self.scopes[self.function_base..];
        *local.iter().rev().find_map(|scope| scope.get(name))?
    }

    pub fn field(&self, name: &str, field: &str) -> Option<Binding> {
        let Binding::Call(key) = self.binding(name)? else {
            return None;
        };
        Binding::field(key, field)
    }

    // A block ending in return/break cannot carry a copy unless an earlier
    // continue bypasses that exit. Keep nested loops' pending copies separate.
    pub fn with_exit(&mut self, exits: bool, walk: impl FnOnce(&mut Self)) {
        if let Some(destination) = self.current.filter(|_| exits) {
            self.pending.push(ExitFrame {
                destination,
                copies: FxHashMap::default(),
            });
            walk(self);
            self.pending.pop();
        } else {
            walk(self);
        }
    }

    pub fn carry_pending(&mut self, label: Option<&str>, position: usize) {
        let destination = match label {
            Some(id) => self
                .labels
                .iter()
                .rev()
                .find(|(name, _)| name == id)
                .map(|(_, key)| *key),
            None => self.current,
        };
        if let Some(key) = destination {
            let scope = self.loops.entry(key).or_default();
            scope.first_continue.get_or_insert(position);
            for frame in &mut self.pending {
                if frame.destination == key {
                    scope.copies.extend(frame.copies.drain());
                }
            }
        }
    }

    pub fn copy_field(&mut self, target: &str, value: Binding) {
        let request = self.request(target);
        if let Some(frame) = self
            .pending
            .last_mut()
            .filter(|f| Some(f.destination) == self.current)
        {
            frame.copies.insert(request, value);
        } else if let Some(scope) = self.active() {
            scope.copies.insert(request, value);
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
        let request = self.request(name);
        if let Some(key) = self.current {
            let scope = self.loops.entry(key).or_default();
            // A replaced subset differs from a request transformed by an unknown helper.
            for copies in self
                .pending
                .iter_mut()
                .filter(|f| f.destination == key)
                .map(|frame| &mut frame.copies)
                .chain(std::iter::once(&mut scope.copies))
            {
                if let Some(Binding::Subset(call)) = copies.remove(&request) {
                    scope.overwritten.insert((call, request.clone()));
                }
            }
            *scope.writes.entry(request).or_default() += 1;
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

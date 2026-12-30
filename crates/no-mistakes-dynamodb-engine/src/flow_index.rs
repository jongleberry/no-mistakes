mod assignments;
pub(crate) mod batch_paths;
mod children;
mod continuing;
pub(crate) mod cursor_loop;
mod fields;
mod untracked;
pub(crate) use fields::{response_mask, subset_mask, DerivedCursor, Fields, CURSOR, ITEMS, KEYS};

use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Binding {
    Written,
    Call(usize),
    ResponseAlternatives(usize),
    PropertyKey(u8),
    NumericConstant,
    Token(usize),
    SavedItems(usize),
    Subset(usize, u8),
}

// An inner pattern with the same spelling must not mutate the outer request.
pub(crate) type Request = (String, Option<usize>);

#[derive(Default)]
pub(crate) struct Response {
    pub items: bool,
    pub ambiguous_items: bool,
    pub definite_items_return: bool,
    pub helper_received_key: bool,
    pub exit_owes_key: bool,
    pub token: bool,
    pub returned: bool,
    pub loss: fields::Loss,
    pub unprocessed: bool,
    pub batch_stripped: bool,
    pub batch_forwarded: bool,
    pub chunk_request: bool,
    pub batch_lost: bool,
    pub bare_return_loss: u8,
    pub requests: Vec<Option<Request>>,
    pub take: bool,
    pub fixed_request: bool,
    pub cursor: Option<Request>,
}

pub(crate) struct CountedUpdate {
    pub request: Request,
    pub restores_original: bool,
}

#[derive(Default)]
pub(crate) struct Loop {
    pub cursor: cursor_loop::LoopCursor,
    pub batch_paths: batch_paths::BatchPaths,
    pub discarded_request: Option<Request>,
    pub exits_after_update: bool,
    pub counted_update: Option<CountedUpdate>,
    parent: Option<usize>,
    pub child_writes: FxHashMap<Request, usize>,
    conditional: usize,
    pub alternatives: Vec<(oxc_span::Span, oxc_span::Span)>,
    pub protected_depth: usize,
    pub carried: Vec<(usize, FxHashMap<Request, Binding>)>,
    break_writes: FxHashMap<Request, Binding>,
    pub terminal: bool,
    pub copies: FxHashMap<Request, Binding>,
    pub overwritten: FxHashSet<(usize, Request)>,
    pub first_continue: Option<usize>,
    pub bounded: bool,
    pub writes: FxHashMap<Request, usize>,
    pub untracked_writes: FxHashSet<Request>,
    // Seen by the loop around this one only: no next pass follows a break.
    break_untracked: FxHashSet<Request>,
    pub retry: bool,
    pub backoff: bool,
}

/// The call position identifies a response even when adjacent sends share a line.
/// Loop facts are keyed separately so a deferred paginator uses its consumer's bounds.
#[derive(Default)]
pub(crate) struct FlowIndex {
    pub function_base: usize,
    callback: untracked::Callback,
    pub conditional_depth: usize,
    pub escaped_var_guards: FxHashSet<usize>,
    pub returnable_cursor_aliases: FxHashMap<u32, Option<fields::DerivedCursor>>,
    pub mutations: FxHashMap<usize, fields::Fields>,
    pub cursor_flow: cursor_loop::CursorFlow,
    pub setters: FxHashMap<usize, Request>,
    pub timers: crate::ts::delay::Timers,
    pub calls: FxHashMap<usize, Response>,
    pub response_alternatives: Vec<(Binding, Option<Binding>)>,
    pub visited_ambiguous_items: FxHashSet<usize>,
    pub excluded_cursor_origin: Option<usize>,
    pub loops: FxHashMap<usize, Loop>,
    pub current: Option<usize>,
    pub labels: Vec<(String, usize)>,
    pending: Vec<continuing::ExitFrame>,
    cleanup: Vec<(std::ops::Range<usize>, usize)>,
    pub block_labels: Vec<(String, std::ops::Range<usize>)>,
    pub switch_loop: Option<usize>,
    pub(crate) cursor_catches: Vec<crate::ts::CursorCatch>,
    pub(crate) terminal_cursor_switches: FxHashSet<u32>,
    pub(crate) cursor_switches: Vec<crate::ts::CursorSwitch>,
    pub(crate) declarations: Vec<FxHashMap<String, usize>>,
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
        self.response_field(key, field)
    }

    pub fn response_field(&self, key: usize, field: &str) -> Option<Binding> {
        let value = Binding::field(key, field)?;
        if matches!(value, Binding::Subset(..))
            && self
                .current
                .and_then(|loop_key| self.loops.get(&loop_key))
                .is_some_and(|scope| scope.batch_paths.may_be_stripped(key))
        {
            return None;
        }
        Some(value)
    }

    pub fn active(&mut self) -> Option<&mut Loop> {
        Some(self.loops.entry(self.current?).or_default())
    }

    pub fn observe(&mut self, name: &str, field: &str) {
        if let Some(response) = self.response(name) {
            response.observe(field);
        }
    }
}

impl Binding {
    pub fn field(key: usize, field: &str) -> Option<Self> {
        match field {
            "last_evaluated_key" | "LastEvaluatedKey" => Some(Self::Token(key)),
            "Items" => Some(Self::SavedItems(key)),
            "unprocessed_items" | "UnprocessedItems" => Some(Self::Subset(key, ITEMS)),
            "unprocessed_keys" | "UnprocessedKeys" => Some(Self::Subset(key, KEYS)),
            _ => None,
        }
    }
}

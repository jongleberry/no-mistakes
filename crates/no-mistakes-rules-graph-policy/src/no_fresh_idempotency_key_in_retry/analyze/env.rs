//! Track storage and value together at each write, relative to retry entry.
use super::flow::Freshness;
use crate::no_fresh_idempotency_key_in_retry::facts::{CallFact, ExprFact, SymId, WriteKind};
use no_mistakes_core::fx::FxHashMap;

#[derive(Default)]
pub(super) struct Env {
    states: FxHashMap<SymId, Vec<State>>,
    pub(super) defaults: Vec<(std::ops::Range<u32>, super::projection::Selection)>,
}

struct State {
    offset: u32,
    value: Freshness,
    storage: Storage,
}

#[derive(Clone)]
pub(super) enum Storage {
    Undefined,
    Null,
    Defined,
    Captured,
    Object(Vec<String>),
    Unknown,
}

impl Env {
    pub(super) fn bound(&self, symbol: SymId) -> bool {
        self.states.contains_key(&symbol)
    }
    pub(super) fn bind(&mut self, symbol: SymId, result: Freshness, storage: Storage) {
        self.assign(symbol, 0, result, storage, false);
    }

    pub(super) fn storage(&self, expr: &ExprFact) -> Storage {
        match expr {
            ExprFact::Undefined => Storage::Undefined,
            ExprFact::Null => Storage::Null,
            ExprFact::Defined | ExprFact::FnRef(_) => Storage::Defined,
            ExprFact::Object(props) => {
                Storage::Object(props.iter().map(|(name, _)| name.clone()).collect())
            }
            ExprFact::Binding {
                symbol,
                prop: None,
                offset,
            } => self
                .at(*symbol, *offset)
                .map_or(Storage::Captured, |state| state.storage.clone()),
            _ => Storage::Unknown,
        }
    }

    // The environment starts empty at retry entry. Only bindings allocated
    // during this attempt (including a caller's locals) can prove a reset.
    pub(super) fn lazy_kind(&self, symbol: SymId, field: Option<&str>, offset: u32) -> WriteKind {
        let Some(state) = self.at(symbol, offset) else {
            return WriteKind::GuardedLazy;
        };
        match (&state.storage, field) {
            (Storage::Captured, Some(_)) | (Storage::Defined | Storage::Object(_), None) => {
                WriteKind::GuardedLazy
            }
            (Storage::Undefined | Storage::Null, None) => WriteKind::Unconditional,
            (Storage::Object(keys), Some(name)) if !keys.iter().any(|key| key == name) => {
                WriteKind::Unconditional
            }
            _ => WriteKind::Conditional,
        }
    }

    pub(super) fn note_field(&mut self, symbol: SymId, offset: u32, name: &str) {
        let Some(state) = self.at(symbol, offset) else {
            return;
        };
        let Storage::Object(mut keys) = state.storage.clone() else {
            return;
        };
        keys.push(name.to_owned());
        self.assign(
            symbol,
            offset,
            state.value.clone(),
            Storage::Object(keys),
            false,
        );
    }

    // Offsets inside a closure describe its definition, not when it runs.
    pub(super) fn for_call(&self) -> Self {
        let mut child = Self::default();
        for (&sym, writes) in &self.states {
            if let Some(state) = writes.last() {
                child.bind(sym, state.value.clone(), state.storage.clone());
            }
        }
        child
    }

    pub(super) fn apply_call(&mut self, child: Self, call: &CallFact, conditional: bool) {
        for (symbol, mut writes) in child.states {
            let Some(state) = writes.pop() else {
                continue;
            };
            if state.offset == 0 || !self.bound(symbol) {
                continue;
            }
            self.assign(symbol, call.offset, state.value, state.storage, conditional);
        }
    }

    pub(super) fn assign(
        &mut self,
        symbol: SymId,
        offset: u32,
        mut value: Freshness,
        mut storage: Storage,
        conditional: bool,
    ) {
        if conditional {
            if matches!(value, Freshness::Stable) {
                value = self.get(symbol, offset);
            }
            value = value.uncertain("conditional assignment may retain an existing key");
            storage = Storage::Unknown;
        }
        self.states.entry(symbol).or_default().push(State {
            offset,
            value,
            storage,
        });
    }

    fn at(&self, symbol: SymId, offset: u32) -> Option<&State> {
        self.states
            .get(&symbol)?
            .iter()
            .rev()
            .find(|state| state.offset <= offset)
    }

    pub(super) fn get(&self, symbol: SymId, offset: u32) -> Freshness {
        self.at(symbol, offset)
            .map_or(Freshness::Stable, |state| state.value.clone())
    }
}

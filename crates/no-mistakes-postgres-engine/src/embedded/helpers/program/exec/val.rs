//! Values and per-path state of one helper execution.

use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;

/// A string and, when the helper itself wrote it, its physical provenance.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Text {
    pub(super) value: String,
    pub(super) prov: Option<RecoveredSql>,
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Obj {
    pub(super) props: std::sync::Arc<Vec<(String, Val)>>,
    /// Other properties exist whose values are not known.
    pub(super) open: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Val {
    Str(Text),
    Bool(bool),
    /// IEEE bits keep structural equality for path state.
    Num(u64),
    Null,
    Undef,
    /// A scalar the call site passed whose value is not known. Under
    /// `Machine::strict` it may be SQL.
    Unknown,
    /// An unknown value that a type annotation or module constant proves is
    /// never SQL, or an import the module cannot resolve, which binds as the
    /// template always did. It binds in either run.
    Scalar,
    /// Call-site non-builder or primitive of unknown value.
    Plain,
    /// [`Self::Unknown`], except that it may be SQL, or hold it: one of these
    /// builders, or a [`Self::Free`] when there is none, that a later spread may
    /// have replaced. Its text is never read, and only a tag that binds every
    /// value may bind it. `Machine::unknown` builds one in every run whenever
    /// an input may hold SQL.
    Hidden(Vec<usize>),
    /// A name the helper does not bind, or a destructured builder field whose
    /// value is not known: it can be tested but never spliced or appended.
    Free,
    Obj(Obj),
    /// An array whose elements are all known.
    Arr(std::sync::Arc<[Val]>),
    /// An array of scalar data whose length and items are not known: the
    /// annotation proves no element can be or hold SQL, so it binds as one
    /// value, but reads of its length or items stay unknown.
    ScalarArray,
    /// A builder, by heap index.
    Sql(usize),
}

impl Val {
    /// Exhaustive, so that a new kind of value has to be placed here.
    pub(super) fn is_unknown(&self) -> bool {
        match self {
            Self::Unknown | Self::Scalar | Self::Plain | Self::Hidden(_) | Self::Free => true,
            Self::ScalarArray => true,
            Self::Str(_) | Self::Bool(_) | Self::Num(_) | Self::Null | Self::Undef => false,
            Self::Obj(_) | Self::Arr(_) | Self::Sql(_) => false,
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Heap {
    pub(super) text: RecoveredSql,
    /// The parameter that received this builder from the caller, if any.
    /// Its prior content is invisible here, so it can be appended to but
    /// never read back as a fragment.
    pub(super) param: Option<usize>,
    /// The caller may hold this builder too: its text can be copied, but
    /// appending to it or returning it fails the run.
    pub(super) lent: bool,
    /// A call that was not run may have appended to it: the text is no longer
    /// known, so reading or returning it fails the run.
    pub(super) lost: bool,
}

/// One execution path: a finite alternative with its own mutable state.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Path {
    scopes: Vec<Vec<(String, Val)>>,
    pub(super) heap: Vec<Heap>,
    /// Outcomes of unknown tests on parameters, so a repeated test agrees.
    decided: Vec<(String, bool)>,
    /// `Some` once the path returned.
    pub(super) returned: Option<Val>,
}

pub(super) fn empty_sql() -> RecoveredSql {
    RecoveredSql {
        invocations: Default::default(),
        sql: String::new(),
        line: 1,
        positions: Vec::new(),
        origins: Vec::new(),
    }
}

impl Path {
    pub(super) fn new() -> Self {
        Self {
            scopes: vec![Vec::new()],
            heap: Vec::new(),
            decided: Vec::new(),
            returned: None,
        }
    }

    pub(super) fn push_scope(&mut self) {
        self.scopes.push(Vec::new());
    }

    pub(super) fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    pub(super) fn bind(&mut self, name: &str, value: Val) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.push((name.to_string(), value));
        }
    }

    pub(super) fn lookup(&self, name: &str) -> Option<&Val> {
        self.scopes
            .iter()
            .rev()
            .flat_map(|scope| scope.iter().rev())
            .find(|(bound, _)| bound == name)
            .map(|(_, value)| value)
    }

    pub(super) fn new_builder(&mut self, text: RecoveredSql, param: Option<usize>) -> Val {
        self.heap.push(Heap {
            text,
            param,
            lent: false,
            lost: false,
        });
        Val::Sql(self.heap.len() - 1)
    }

    /// A slot for a builder this helper has no text of. It only records whether a
    /// call that was not run could reach that builder.
    pub(super) fn hidden_slot(&mut self) -> usize {
        self.heap.push(Heap {
            text: empty_sql(),
            param: None,
            lent: false,
            lost: false,
        });
        self.heap.len() - 1
    }

    /// A caller's fragment, whose text is known.
    pub(super) fn lend(&mut self, text: RecoveredSql) -> Val {
        self.heap.push(Heap {
            text,
            param: None,
            lent: true,
            lost: false,
        });
        Val::Sql(self.heap.len() - 1)
    }

    pub(super) fn decision(&self, key: &str) -> Option<bool> {
        self.decided
            .iter()
            .find(|(known, _)| known == key)
            .map(|(_, value)| *value)
    }

    pub(super) fn decide(&mut self, key: Option<String>, value: bool) {
        if let Some(key) = key {
            self.decided.push((key, value));
        }
    }
}

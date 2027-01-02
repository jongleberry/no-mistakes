//! Closed helper bodies defer unsupported syntax until execution reaches it.

use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;

pub mod exec;
pub mod lower;
mod param;
mod projection;
mod scalar_record;
mod scalar_type;
mod silent;
pub use param::{Field, Param};
pub use scalar_type::ScalarType;
pub use silent::CallArg;

/// Physical position of an expression in the helper's own module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark {
    pub line: u32,
    pub origin: u32,
}

#[derive(Clone, PartialEq, Eq)]
pub struct FrozenField {
    pub name: String,
    pub sql: RecoveredSql,
}

/// One key of a frozen literal record returned by a guarded helper.
#[derive(Clone, PartialEq, Eq)]
pub struct FrozenEntry {
    pub key: String,
    pub fields: Vec<FrozenField>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Program {
    pub params: Vec<Param>,
    pub body: Vec<Stmt>,
    /// Parameter index that selects `frozen_entries`. `None` for ordinary bodies.
    pub frozen_key: Option<usize>,
    pub frozen_entries: Vec<FrozenEntry>,
    /// Private frozen string lookup with throwing type and own-key guards.
    pub frozen_strings: Vec<(String, RecoveredSql)>,
    pub scalar_fields: Vec<String>,
    /// Constant `.join()` text by exact call span (filled after the walk).
    pub joins: std::sync::Arc<crate::fx::FxHashMap<(u32, u32), String>>,
    /// Closed module lists of strings, by name (filled with `joins`).
    pub lists: std::sync::Arc<Lists>,
    /// Only a returned join makes this a SQL helper.
    pub join_only: bool,
    /// Not a SQL helper; kept only for call-site `keeps_builders_with` checks.
    pub read_only: bool,
    /// Lowered from a top-level function: a name that it does not bind is no local of its caller.
    pub top_level: bool,
}

pub type Lists = crate::fx::FxHashMap<String, Vec<String>>;

impl Program {
    pub fn new(params: Vec<Param>, body: Vec<Stmt>) -> Self {
        let scalar_fields = scalar_record::fields(&params, &body);
        Self {
            params,
            body,
            scalar_fields,
            frozen_key: None,
            frozen_entries: Vec::new(),
            frozen_strings: Vec::new(),
            joins: Default::default(),
            lists: Default::default(),
            join_only: false,
            read_only: false,
            top_level: false,
        }
    }

    pub fn destructures(&self) -> bool {
        self.params.iter().any(|param| param.fields.is_some())
    }

    /// The answer for a call this program could not run.
    pub fn failure(&self) -> exec::Callee {
        if self.read_only || self.join_only || self.destructures() {
            exec::Callee::without_program(self.is_silent())
        } else {
            exec::Callee::Failed
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct SwitchArm {
    pub cases: Vec<String>,
    pub value: Expr,
    pub mark: Mark,
}

#[derive(Clone, PartialEq, Eq)]
pub enum Stmt {
    Let(String, Expr),
    Expr(Expr),
    If(Expr, Vec<Stmt>, Vec<Stmt>),
    Return(Option<Expr>, Mark),
    LengthGuard(String, usize),
    BoundFilter(Box<BoundFilter>),
    Throw,
    /// `for (const name of iterable) body`, unrolled over a known array.
    ForOf(String, Expr, Vec<Stmt>),
    /// Literal returns and a proven throwing `default`.
    Switch(Expr, Vec<SwitchArm>, Option<Expr>),
    /// `try { body } catch (param) { handler } finally { finalizer }`.
    Try(Vec<Stmt>, Option<String>, Vec<Stmt>, Vec<Stmt>),
    /// Object destructuring; `exec` fails closed, `silent` tracks each binding.
    Destructure(Vec<(String, Expr)>),
    Opaque,
}

#[derive(Clone, PartialEq, Eq)]
pub struct BoundFilter {
    test: Expr,
    values: String,
    filters: String,
    value: Expr,
    pieces: Vec<RecoveredSql>,
    length: Mark,
}

#[derive(Clone, PartialEq, Eq)]
pub enum Entry {
    Prop(String, Expr),
    Spread(Expr),
}

/// `list.map(name => text).join('sep')` over a module list, a parameter or
/// an array literal. The callback builds a value or calls a formatter.
#[derive(Clone, PartialEq, Eq)]
pub struct Columns {
    pub list: Expr,
    pub map: Option<(String, Expr)>,
    pub separator: String,
}

#[derive(Clone, PartialEq, Eq)]
pub enum Expr {
    /// A string literal, kept with its physical positions.
    Lit(RecoveredSql),
    Bool(bool),
    Null,
    Undefined,
    Num,
    Number(u64),
    Ident(String),
    /// An untagged template: every interpolation must be a literal string.
    Template(Vec<RecoveredSql>, Vec<(Expr, Mark)>),
    /// A trusted-tag template: interpolations are binds or inlined fragments.
    Sql(Vec<RecoveredSql>, Vec<(Expr, Mark)>, bool),
    RawSql(Vec<RecoveredSql>, Vec<(Expr, Mark)>),
    Member(Box<Expr>, String),
    /// A runtime key must resolve to a literal own-property name before use.
    ComputedMember(Box<Expr>, Box<Expr>),
    Object(Vec<Entry>),
    Array(Vec<Expr>),
    Cond(Box<Expr>, Box<Expr>, Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Nullish(Box<Expr>, Box<Expr>),
    Not(Box<Expr>),
    /// `left === right` (strict) or `left == right`, negated for `!==`/`!=`.
    Eq(Box<Expr>, Box<Expr>, bool, bool),
    /// A string literal tested with `in` against a parameter.
    HasKey(String, String),
    Add(Box<Expr>, Box<Expr>),
    Append(Box<Expr>, Box<Expr>, Mark),
    Call(String, Vec<Expr>, u32),
    /// `receiver.method(args)` or `new callee(args)`; only read by `silent`.
    Method(Box<Expr>, Vec<Expr>),
    /// Pure global read (`JSON.stringify` with no replacer, `null`/`undefined`, or literal keys).
    Pure(Vec<Expr>),
    /// `typeof value`: a string, exact when the value is.
    Typeof(Box<Expr>),
    /// Literal regular expression guarding an immediate throw.
    RegexRejection(String),
    /// Only decided on a primitive argument to the global Date check.
    DateInstance(String),
    /// Read-only syntax (`RegExp`, arithmetic/comparisons); `exec` fails.
    ReadOnly(Vec<Expr>),
    /// `await expr`; `exec` fails, `keeps_builders` checks the inner value.
    Await(Box<Expr>),
    /// Non-async arrow or function expression; `exec` fails.
    Callback(Vec<String>, Vec<Stmt>),
    /// `receiver.join('sep')`: constant text or a list this helper formats.
    Join(Mark, u32, Option<Box<Columns>>, Box<Expr>),
    Opaque,
}

#[cfg(test)]
mod tests;

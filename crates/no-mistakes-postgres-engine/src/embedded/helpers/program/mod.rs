//! A closed, data-only model of a helper function's body.
//!
//! Lowered once per file ([`lower`]) and executed per call site ([`exec`]).
//! Unsupported syntax lowers to `Opaque`, failing only when reached.

use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;

pub mod exec;
pub mod lower;
mod scalar_record;
mod silent;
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
            joins: Default::default(),
            lists: Default::default(),
            join_only: false,
            read_only: false,
            top_level: false,
        }
    }

    /// Whether a parameter is destructured.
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
pub struct Param {
    pub name: String,
    /// Annotated as the `SQLStatement` type: the only parameter that may
    /// receive a caller's builder.
    pub builder: bool,
    /// Annotated as a string, number or boolean, so it cannot hold a builder.
    pub scalar: bool,
    pub default: Option<Expr>,
    /// The names an object pattern binds; `name` is then empty.
    pub fields: Option<Vec<Field>>,
}

/// One `key: name = default` of a destructured parameter.
#[derive(Clone, PartialEq, Eq)]
pub struct Field {
    pub key: String,
    pub name: String,
    /// May hold SQL (including in a union or SQL-building default).
    pub builder: bool,
    /// Like [`Param::scalar`].
    pub scalar: bool,
    pub default: Option<Expr>,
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
    /// Ends the path: the helper never returns, so the executor never runs.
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
pub enum Entry {
    Prop(String, Expr),
    Spread(Expr),
}

/// `list.map(name => text).join('sep')` over a module list, a parameter or an
/// array literal. The callback can only build a value.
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
    Add(Box<Expr>, Box<Expr>),
    Append(Box<Expr>, Box<Expr>, Mark),
    Call(String, Vec<Expr>, u32),
    /// `receiver.method(args)` or `new callee(args)`; only read by `silent`.
    Method(Box<Expr>, Vec<Expr>),
    /// Pure global read (`JSON.stringify` with no replacer, `null`/`undefined`, or literal keys).
    Pure(Vec<Expr>),
    /// Read-only syntax (`RegExp`, `typeof`, arithmetic/comparisons); `exec` fails.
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

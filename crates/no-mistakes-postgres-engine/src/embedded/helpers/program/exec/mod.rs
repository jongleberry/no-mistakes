//! Runs a lowered helper against the abstract arguments of one call.
//!
//! Tests that depend only on known values are decided; tests on unknown
//! scalars fork the path into both alternatives (at most
//! [`MAX_EMBEDDED_SQL_VARIANTS`] live paths). A path that throws ends. Every
//! unsupported construct, unresolvable callee or read of a caller-owned
//! builder fails the whole run, so the call stays `Dynamic`.

mod alias;
mod applied;
mod bind;
mod call;
mod call_arg;
mod choice;
mod columns;
mod expr;
mod forms;
mod graph;
mod loops;
pub(crate) mod ops;
mod outcome;
mod sql;
mod sql_eval;
mod stmt;
mod val;

use super::Program;
use crate::embedded::helpers::SiteArg;
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;
use crate::embedded::MAX_EMBEDDED_SQL_VARIANTS;
use std::path::Path as FsPath;
use val::Val;

/// Deepest chain of helper-calls-helper that is followed.
pub const MAX_CALL_DEPTH: u8 = 8;

/// What a helper call produced on one path.
#[derive(Clone, PartialEq, Eq)]
pub enum Ret {
    /// Nothing, or a value that holds no builder.
    Void,
    /// A value that is not known to the caller and may hold a builder: one the
    /// caller passed at these parameter indexes, or one of the helper's own.
    Held(Vec<usize>),
    /// A string the helper built, with provenance when it wrote it.
    Str(String, Option<RecoveredSql>),
    /// A fresh builder.
    Sql(RecoveredSql),
    /// A closed object whose `text` property holds proven SQL text. `Some` when
    /// its other properties hold a builder, as in [`Self::Held`].
    TextObj(RecoveredSql, Option<Vec<usize>>),
    /// The builder the caller passed at this parameter index.
    Param(usize),
}

#[derive(Clone, PartialEq, Eq)]
pub struct Outcome {
    pub ret: Ret,
    /// Text appended to each parameter that received a builder. `None` when a
    /// call that was not run may have changed a builder given there, itself or
    /// in an object.
    pub suffixes: Vec<(usize, Option<RecoveredSql>)>,
}

/// Result of asking for a helper by name.
pub enum Callee {
    /// No program of that name, or one that destructures a parameter and could
    /// not be run. It may change SQL. A statement call is skipped in a strict
    /// run when `keeps_builders` accepts it, and otherwise only in a run that
    /// is not strict, losing the text of every builder it can reach.
    Unresolved,
    /// Not run either, but its whole body is known and cannot change any SQL.
    Silent,
    /// A program that destructures nothing could not be run for these
    /// arguments, or the call is recursive or too deep to follow.
    Failed,
    Done(Vec<Outcome>),
}

impl Callee {
    /// The answer for a function that has no program.
    pub fn without_program(silent: bool) -> Self {
        if silent {
            Self::Silent
        } else {
            Self::Unresolved
        }
    }
}

/// Looks helpers up in the module being executed (and beyond, for imports).
pub trait Callees {
    /// `strict` is the caller's (see [`run`]).
    fn call(&mut self, name: &str, args: &[SiteArg], strict: bool) -> Callee;

    /// Whether the callee is imported from an external, non-tag package.
    fn external_scalar(&mut self, _name: &str) -> bool {
        false
    }

    /// Whether `name` is a scalar constant of the module, such as an imported
    /// number or text. What the module proves a fragment stays unbound; a
    /// proven scalar binds, and so does a name the module cannot resolve, the
    /// reading a helper template always had. The default keeps every free
    /// name unbound.
    fn scalar_constant(&mut self, _name: &str) -> bool {
        false
    }

    /// Whether `name.member` selects a scalar constant through a namespace
    /// import. The default keeps every member unbound.
    fn scalar_member_constant(&mut self, _name: &str, _member: &str) -> bool {
        false
    }

    /// Whether the helper is known to append to no builder for these call-site
    /// arguments ([`Program::keeps_builders_with`]).
    fn keeps_builders(&mut self, name: &str, args: &[super::CallArg]) -> bool;
}

pub(super) struct Machine<'a> {
    pub(super) stamp: Option<&'a FsPath>,
    pub(super) callees: &'a mut dyn Callees,
    pub(super) params: Vec<String>,
    pub(super) joins: &'a crate::fx::FxHashMap<(u32, u32), String>,
    pub(super) lists: &'a super::Lists,
    /// A value that is not known may be SQL unless its shape or type proves otherwise.
    pub(super) strict: bool,
}

/// Every alternative outcome of `program` called with `args`, or `None`.
/// `stamp` is the module recorded as the origin of the program's own text
/// (`None` when it is the executor's own module).
///
/// A `strict` run fails instead of reading an unknown value as a scalar, and so
/// does every helper it calls. Destructured parameters and fragment arguments
/// need one: a run that is not strict fails on them, so that a call which holds
/// them never rests on a value some other helper only assumed to be a scalar.
/// An object with unknown properties is let in, and fails the run once it reads
/// a fragment in there.
pub fn run<'a>(
    program: &'a Program,
    args: &[SiteArg],
    stamp: Option<&FsPath>,
    callees: &'a mut dyn Callees,
    strict: bool,
) -> Option<Vec<Outcome>> {
    run_with_lists(program, args, stamp, callees, strict, &program.lists)
}

pub(crate) fn run_with_lists<'a>(
    program: &'a Program,
    args: &[SiteArg],
    stamp: Option<&FsPath>,
    callees: &'a mut dyn Callees,
    strict: bool,
    lists: &'a super::Lists,
) -> Option<Vec<Outcome>> {
    if args.iter().any(|arg| matches!(arg, SiteArg::Spread)) {
        return None;
    }
    if choice::present(args) {
        return choice::run(program, args, stamp, callees, strict, lists);
    }
    let given = |arg: &SiteArg| arg.holds_fragment() && !matches!(arg, SiteArg::OpenObject(_));
    if program.read_only || (!strict && (program.destructures() || args.iter().any(given))) {
        return None;
    }
    let mut machine = Machine {
        stamp,
        callees,
        params: bind::names(program),
        joins: &program.joins,
        lists,
        strict,
    };
    let (path, builders) = machine.bind_arguments(program, args)?;
    let paths = machine.block(&program.body, vec![path])?;
    let mut outcomes = Vec::new();
    for path in paths {
        let scalar = !matches!(path.returned, None | Some(Val::Undef));
        let outcome = machine.outcome(path, &builders)?;
        // `Void` reads as `undefined`, which would decide a test on a scalar.
        if strict && scalar && outcome.ret == Ret::Void {
            return None;
        }
        if !outcomes.contains(&outcome) {
            outcomes.push(outcome);
        }
    }
    (!crate::embedded::forms_limit::over(outcomes.len(), MAX_EMBEDDED_SQL_VARIANTS))
        .then_some(outcomes)
}

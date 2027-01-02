//! Summaries of exported SQL helpers and the call sites that need them.

use super::fragment_arg::FragmentArg;
use super::split::Marker;
use super::template::{Spliced, TemplateHelper};
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;
use crate::embedded::EmbeddedSqlCall;
use std::path::Path;

/// A string literal passed to a helper, plus where it was written.
///
/// `line == 0` means the location was not recorded (a value rebuilt inside a
/// helper, or a synthetic site). The splice then keeps the `${param}` line.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LiteralArg {
    pub text: String,
    pub line: u32,
    pub origin: u32,
}

impl LiteralArg {
    pub fn bare(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            line: 0,
            origin: 0,
        }
    }

    fn splice<'a>(&'a self, caller: &Path) -> Spliced<'a> {
        Spliced {
            text: std::borrow::Cow::Borrowed(&self.text),
            at: (self.line > 0).then(|| Marker {
                line: self.line,
                path: Some(caller.to_path_buf()),
                origin: self.origin,
            }),
        }
    }
}

impl From<&str> for LiteralArg {
    fn from(text: &str) -> Self {
        Self::bare(text)
    }
}

impl From<String> for LiteralArg {
    fn from(text: String) -> Self {
        Self::bare(text)
    }
}

/// One argument of an imported-helper call, as far as the walk can tell.
/// Share immutable children so copying a holder costs one reference per
/// edge, even when many paths lead to the same fragment.
#[derive(Debug, Clone, Eq)]
pub enum SiteArg {
    Literal(LiteralArg),
    Bool(bool),
    Null,
    Undefined,
    /// An object literal whose properties are all values the walk can classify.
    Object(std::sync::Arc<[(String, SiteArg)]>),
    /// An object that holds a fragment or a [`Self::Hidden`], and has other
    /// properties that are not known. Any other object with unknown properties is
    /// a [`Self::Scalar`].
    OpenObject(std::sync::Arc<[(String, SiteArg)]>),
    /// An array literal whose elements are all classifiable values.
    Array(std::sync::Arc<[SiteArg]>),
    /// An identifier or number. It never contributes SQL text.
    Scalar,
    /// Scalar data that can cross the helper boundary, including literal
    /// exports and calls to external packages outside SQL tag modules.
    ProvenScalar,
    /// An identifier bound by an import, whose export the per-file walk cannot
    /// see. The completion resolves it against the exporting module: a recorded
    /// scalar becomes [`Self::ProvenScalar`], a fragment with known text a
    /// [`Self::Fragment`], a fragment without it [`Self::Hidden`], and an export
    /// with no record [`Self::Scalar`]. A program never runs on it unresolved.
    Imported(String),
    /// The object remains readable only if completion proves the earlier
    /// imported call merely projected fields into a trusted SQL template.
    AfterRead(std::sync::Arc<(String, SiteArg)>),
    /// Possible field replacements. Only explicit scalar exports can discharge them.
    WrittenImports(std::sync::Arc<[String]>),
    /// Imports that feed an awaited value. The lexical walk checked their
    /// arguments. Each return still needs a data proof from its own module.
    CallResults(std::sync::Arc<[super::LookupCall]>),
    /// A call of an imported function. The completion reads the export's
    /// return before trusting the result as a scalar or a fragment.
    ImportedCall(std::sync::Arc<(String, Vec<SiteArg>)>),
    /// Call-site value proven not to be or hold a builder.
    Plain,
    /// One of these values, each the result of a conditional arm the walk read.
    Choice(std::sync::Arc<[SiteArg]>),
    /// A value that is not known and may be a builder of the helper that makes
    /// the call, or hold one. The callee may carry it around, but has no text.
    Hidden,
    /// A spread argument; runtime expansion makes parameter positions unprovable.
    Spread,
    /// A SQL builder whose text precedes the call's hole.
    Builder,
    /// A SQL fragment whose text is known, given to be read (see [`ImportedSite::base`]).
    Fragment(FragmentArg),
}

/// An imported helper called from this file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SiteKind {
    /// A complete statement passed by imported name.
    ExecutorText,
    /// A helper with unclassified arguments passed directly to an executor,
    /// or a zero-argument helper whose result is used as an append builder.
    /// Both require a fresh, argument-independent return.
    BoundReturn,
    Sql,
    PlainClause,
    ParameterizedMember,
    ConstRecord,
    /// A template hole naming an imported constant. A fragment export leaves
    /// the call unresolved; anything else the constant may hold is a bound value.
    ConstantHole,
    /// The same hole in a relation position, where a non-fragment scalar is
    /// still SQL identifier text rather than a value PostgreSQL can bind.
    ConstantRelationHole,
    /// No helper: the place after a returned statement and what was appended to
    /// it here. Its text is what [`ImportedSite::given`] adds. Holds the index of
    /// the helper call that returned the statement.
    Given(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedSite {
    /// The callee's local name; the projection looks up its import binding.
    pub local: String,
    /// Static export selected from a runtime namespace import, for constants only.
    pub member: Option<String>,
    /// Plain text is legal only inside an ordinary template's complete SQL.
    pub kind: SiteKind,
    pub args: Vec<SiteArg>,
    /// The call's result feeds an expression (not just a statement), so a
    /// builder helper must hand back the builder it was given.
    pub value_used: bool,
    /// Line of the call in the caller's file.
    pub line: u32,
    /// `Some(allow_fragment)` reads an exported constant instead of calling a helper.
    /// The flag says whether this use accepts a tagged fragment.
    pub constant: Option<bool>,
    /// What later calls did to the statement this site returned, in order.
    pub given: Vec<super::GivenStep>,
}

/// Executor SQL that is complete once the holes of `sites` are filled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingImportedSql {
    /// The executor call's source span, as recorded in `call_spans`.
    pub span: (u32, u32),
    /// The arm of the call's object query that this completes, instead of the call.
    pub arm: Option<usize>,
    /// The call with hole markers still in `sql_text`.
    pub template: EmbeddedSqlCall,
    pub sites: Vec<(usize, ImportedSite)>,
    /// Hole indexes that must take the same alternative, keyed by site index.
    pub correlation: crate::fx::FxHashMap<usize, u32>,
}

/// A helper function that is summarized once, where it is declared.
#[derive(Clone, PartialEq, Eq)]
pub enum HelperSummary {
    /// Fixed text; arguments never reach the SQL.
    Static(RecoveredSql),
    /// Untagged template over its own parameters.
    Template(TemplateHelper),
    /// Appends fixed fragments to one `SQLStatement` parameter and returns it.
    Builder(BuilderHelper),
}

#[derive(Clone, PartialEq, Eq)]
pub struct BuilderHelper {
    pub parameter_index: usize,
    pub parameter_count: usize,
    /// Everything the helper appends, in order.
    pub suffix: RecoveredSql,
}

#[path = "summary_fill.rs"]
mod fill;

impl ImportedSite {
    /// The local spelling used by the caller, for diagnostic text only.
    pub fn input_name(&self) -> Option<Box<str>> {
        if self.local.is_empty() {
            return None;
        }
        Some(match &self.member {
            Some(member) => format!("{}.{member}", self.local).into(),
            None => self.local.as_str().into(),
        })
    }
}

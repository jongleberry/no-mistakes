//! Summaries of exported SQL helpers and the call sites that need them.

use super::fragment_arg::FragmentArg;
use super::split::{with_origin_entry, Marker};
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
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SiteArg {
    Literal(LiteralArg),
    Bool(bool),
    Null,
    Undefined,
    /// An object literal whose properties are all values the walk can classify.
    Object(Vec<(String, SiteArg)>),
    /// An object that holds a fragment or a [`Self::Hidden`], and has other
    /// properties that are not known. Any other object with unknown properties is
    /// a [`Self::Scalar`].
    OpenObject(Vec<(String, SiteArg)>),
    /// An array literal whose elements are all classifiable values.
    Array(Vec<SiteArg>),
    /// An identifier or number. It never contributes SQL text.
    Scalar,
    /// An identifier bound by an import, whose export the per-file walk cannot
    /// see. The completion resolves it against the exporting module: a proven
    /// scalar becomes [`Self::Scalar`], a fragment with known text a
    /// [`Self::Fragment`], anything else [`Self::Hidden`]. A program never
    /// runs on it unresolved.
    Imported(String),
    /// Call-site value proven not to be or hold a builder.
    Plain,
    /// One of these values, each the result of a conditional arm the walk read.
    Choice(Vec<SiteArg>),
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

impl HelperSummary {
    /// The text that fills a call's hole.
    ///
    /// Helper text is attributed to `helper`. A string literal spliced into a
    /// template is attributed to `caller` instead, at the literal's own line.
    pub fn fill(&self, site: &ImportedSite, helper: &Path, caller: &Path) -> Option<RecoveredSql> {
        let builders = site
            .args
            .iter()
            .filter(|arg| **arg == SiteArg::Builder)
            .count();
        let recovered = match self {
            Self::Static(sql) if builders == 0 => sql.clone(),
            Self::Template(template) if builders == 0 => {
                let literals = site
                    .args
                    .iter()
                    .map(|arg| match arg {
                        SiteArg::Literal(literal) => Some(literal.splice(caller)),
                        _ => None,
                    })
                    .collect::<Option<Vec<_>>>()?;
                template.apply(&literals)?
            }
            Self::Builder(builder)
                if builders == 1
                    && site.args.len() == builder.parameter_count
                    && site.args.get(builder.parameter_index) == Some(&SiteArg::Builder) =>
            {
                builder.suffix.clone()
            }
            _ => return None,
        };
        Some(with_origin_entry(recovered).with_source_file(helper))
    }
}

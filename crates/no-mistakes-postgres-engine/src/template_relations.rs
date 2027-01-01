//! The relations the trusted SQL templates of one TS/JS file name, including
//! templates no executor receives.
use crate::embedded::TrustedSqlTag;
use no_mistakes_postgres_sql::SqlAccess;
use oxc_ast::ast::Program;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

mod chains;
mod executors;
mod tags;
mod units;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TemplateRelation {
    pub line: u32,
    pub schema: Option<String>,
    pub name: String,
    pub access: SqlAccess,
}

/// Why a part of a file says nothing, or less than all, about its relations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unresolved {
    ParseError,
    UnknownTag,
    UnparsedTemplate,
    DynamicRelation,
    UnreadInterpolation,
    UnreadAppend,
    UnreadStatement,
    UnreadArgument,
}

impl Unresolved {
    pub fn code(self) -> &'static str {
        match self {
            Self::ParseError => "parse-error",
            Self::UnknownTag => "unknown-tag",
            Self::UnparsedTemplate => "unparsed-template",
            Self::DynamicRelation => "dynamic-relation",
            Self::UnreadInterpolation => "unread-interpolation",
            Self::UnreadAppend => "unread-append",
            Self::UnreadStatement => "unread-statement",
            Self::UnreadArgument => "unread-argument",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TemplateRelationFacts {
    pub dynamic_relations: BTreeSet<(u32, String, SqlAccess)>,
    pub relations: BTreeSet<TemplateRelation>,
    /// Qualifiers of columns whose table the template does not name.
    pub qualifiers: BTreeSet<(u32, String)>,
    pub unresolved: BTreeSet<(u32, Unresolved)>,
}

/// What the parser said about a program it could only partly read.
#[derive(Debug, Clone, Copy)]
pub struct ParseFailure {
    /// Byte offset of its first diagnostic.
    pub offset: Option<usize>,
}

/// Which SQL tags, exported constants and named executors one request trusts.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TemplateRelationOptions {
    /// Exact input paths and named exports, shared across the batch's file targets.
    pub constants: std::sync::Arc<BTreeMap<std::path::PathBuf, BTreeSet<String>>>,
    pub tags: Vec<TrustedSqlTag>,
    pub identifier_helpers: BTreeMap<TrustedSqlTag, usize>,
    pub executors: Option<crate::embedded::EmbeddedSqlOptions>,
}

/// Read every template tagged by one of `tags`, resolved by binding, from a
/// program the caller has parsed from `source`.
pub fn template_relations_from_program(
    path: &Path,
    program: &Program<'_>,
    source: &str,
    tags: &[TrustedSqlTag],
    failure: Option<ParseFailure>,
) -> TemplateRelationFacts {
    let options = TemplateRelationOptions {
        identifier_helpers: Default::default(),
        constants: Default::default(),
        tags: tags.to_vec(),
        executors: None,
    };
    template_relations_with_options(path, program, source, &options, failure)
}

/// Read selected constants and templates tagged by `options.tags`. When `options.executors` is
/// set, read every SQL argument passed to those configured executors.
pub fn template_relations_with_options(
    path: &Path,
    program: &Program<'_>,
    source: &str,
    options: &TemplateRelationOptions,
    failure: Option<ParseFailure>,
) -> TemplateRelationFacts {
    let mut facts = TemplateRelationFacts::default();
    // A recovered parse still reports what it found, beside the reason.
    if let Some(failure) = failure {
        let line = failure
            .offset
            .map_or(1, |offset| units::line(source, offset));
        facts.unresolved.insert((line, Unresolved::ParseError));
    }
    let constants = options.constants.get(path);
    if let Some(executors) = &options.executors {
        let mut embedded_opts = executors.clone().with_trusted_sql_tags(&options.tags);
        let track_builders = !options.tags.is_empty() && source.contains("append");
        embedded_opts.track_composed_builders = track_builders;
        embedded_opts.read_namespace_executors = true;
        let embedded = crate::embedded::extract_embedded_sql_from_program(
            path,
            program,
            source,
            &embedded_opts,
        );
        let mut units = if options.tags.is_empty() && constants.is_none() {
            units::Units::default()
        } else {
            let executor_call_starts = embedded
                .call_spans
                .iter()
                .map(|&(start, _)| start)
                .collect();
            units::collect(
                program,
                source,
                options,
                constants,
                &executor_call_starts,
                &mut facts.unresolved,
            )
        };
        let chains = if track_builders {
            chains::from_builders(&embedded.composed_builders)
        } else {
            Vec::new()
        };
        let trusted_arg_calls = std::mem::take(&mut units.trusted_arg_calls);
        units::read(units, chains, &mut facts);
        executors::read(&embedded, &trusted_arg_calls, &mut facts);
    } else {
        let units = if options.tags.is_empty() && constants.is_none() {
            units::Units::default()
        } else {
            units::collect(
                program,
                source,
                options,
                constants,
                &std::collections::HashSet::new(),
                &mut facts.unresolved,
            )
        };
        let chains = if options.tags.is_empty() {
            Vec::new()
        } else {
            chains::collect(path, program, source, &options.tags)
        };
        units::read(units, chains, &mut facts);
    }
    facts
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

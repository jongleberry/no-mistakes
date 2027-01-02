//! Each trusted template, and each string appended to one, is read on its own.
use super::tags::{Bindings, Trust};
use super::TemplateRelationOptions;
use super::Unresolved;
use no_mistakes_postgres_sql::template_relations::{RenderedTemplate, SqlTemplateRelation};
use oxc_ast::{ast, AstKind};
use oxc_semantic::SemanticBuilder;
use std::cell::OnceCell;
use std::collections::{BTreeSet, HashSet};

mod appends;
mod constants;
mod copied;
mod dynamic;
mod edges;
mod fragments;
mod identifiers;
mod pieces;
mod read;
mod receivers;
pub(super) use read::read;

/// One text to parse, starting on `line`.
pub(super) struct Unit {
    pub(super) line: u32,
    pub(super) end_line: u32,
    /// Where its literal starts in the source.
    pub(super) start: u32,
    /// The source line of each line of the text.
    pub(super) lines: Vec<u32>,
    /// The first literal piece, to find the unit inside a composed chain.
    pub(super) head: String,
    pub(super) rendered: RenderedTemplate,
    members: std::collections::BTreeMap<usize, (u32, String)>,
}

impl Unit {
    /// The source line of the one-based `line` of the text.
    fn source_line(&self, line: u32) -> u32 {
        let index = (line as usize).saturating_sub(1);
        *self.lines.get(index).unwrap_or(&self.end_line)
    }
}

/// Every text of a file, and which of them a builder is composed from.
#[derive(Default)]
pub(super) struct Units {
    dynamic: dynamic::Candidates,
    pub(super) texts: Vec<Unit>,
    pub(super) composed: HashSet<u32>,
    /// Start offsets of calls whose first argument is a trusted SQL fragment.
    pub(super) trusted_arg_calls: HashSet<u32>,
}

/// What a composed `.append` chain adds: relations at their source lines, and
/// the text of the chain with the lines it covers.
pub(super) struct Chain {
    pub(super) sql: String,
    pub(super) lines: BTreeSet<u32>,
    pub(super) relations: Vec<(u32, SqlTemplateRelation)>,
    /// The line the chain starts on.
    pub(super) line: u32,
    pub(super) qualifiers: Vec<(u32, String)>,
    pub(super) dynamic_lines: Vec<u32>,
    pub(super) unread_statement: bool,
    /// Some of it is not read, or its end is missing. It adds relations, and
    /// takes back nothing that is reported about its templates.
    pub(super) partial: bool,
}

pub(super) fn line(source: &str, offset: usize) -> u32 {
    no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line(source, offset)
}

pub(super) fn collect<'a>(
    program: &'a ast::Program<'a>,
    source: &str,
    options: &TemplateRelationOptions,
    constants: Option<&BTreeSet<String>>,
    executor_call_starts: &HashSet<u32>,
    unresolved: &mut BTreeSet<(u32, Unresolved)>,
) -> Units {
    let built = SemanticBuilder::new().with_build_nodes(true).build(program);
    let tags = &options.tags;
    let bindings = Bindings {
        identifier_helpers: &options.identifier_helpers,
        semantic: &built.semantic,
        tags,
        imports: OnceCell::new(),
        writes: if tags.iter().any(|tag| tag.name.contains('.')) {
            crate::query_annotation::trust::tag_writes(program)
        } else {
            HashSet::new()
        },
    };
    let mut units = Units::default();
    let mut memo = fragments::FragmentMemo::default();
    for node in built.semantic.nodes().iter() {
        match node.kind() {
            export @ (AstKind::ExportDeclaration(_) | AstKind::ExportNamedDeclaration(_))
                if matches!(
                    built.semantic.nodes().parent_kind(node.id()),
                    AstKind::Program(_)
                ) =>
            {
                if let Some(names) = constants {
                    bindings.constants(export, names, source, &mut units);
                }
            }
            _ if tags.is_empty() => continue,
            AstKind::TaggedTemplateExpression(tagged) => match bindings.tag(&tagged.tag) {
                Trust::Trusted => units.texts.push(bindings.template(&tagged.quasi, source)),
                Trust::Unknown => {
                    let start = tagged.quasi.span.start as usize;
                    unresolved.insert((line(source, start), Unresolved::UnknownTag));
                }
                Trust::Other => {}
            },
            AstKind::CallExpression(call) => {
                bindings.appended(call, source, &mut units, unresolved);
                if let Some(expr) = executor_call_starts
                    .contains(&call.span.start)
                    .then(|| call.arguments.first().and_then(|arg| arg.as_expression()))
                    .flatten()
                {
                    let non_empty = !matches!(
                        no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(expr),
                        ast::Expression::StringLiteral(lit) if lit.value.is_empty()
                    );
                    if non_empty
                        && bindings.is_contained_fragment(expr, executor_call_starts, 0, &mut memo)
                    {
                        units.trusted_arg_calls.insert(call.span.start);
                    } else if bindings.has_handed_interpolation(
                        expr,
                        executor_call_starts,
                        0,
                        &mut memo,
                    ) {
                        let start = call.span.start as usize;
                        unresolved.insert((line(source, start), Unresolved::UnreadArgument));
                    }
                }
            }
            _ => {}
        }
    }
    units
}

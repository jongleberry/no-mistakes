//! Low-effort SQL inputs from the request's parsed program and semantic bindings.
pub(crate) mod literal_projection;
pub(crate) mod statement_policy;
use super::EmbeddedSqlOptions;
use crate::codebase::ts_source::{facts::TsFileFacts, unwrap_ts_wrappers};
use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{BindingPattern, CallExpression, Expression, Program, VariableDeclaration};
use oxc_ast_visit::{walk, Visit};

type Span = (u32, u32);
fn span(value: oxc_span::Span) -> Span {
    (value.start, value.end)
}

#[derive(Clone, Debug)]
pub(crate) enum Input {
    Sql {
        text: String,
        source_span: Span,
        holes: Vec<(String, Option<String>)>,
        parameterized: Option<usize>,
        positions: Vec<super::EmbeddedSqlSourcePosition>,
    },
    Recovered(std::sync::Arc<helper_recovery::Recovered>),
    Reference(Span),
    Unknown,
}
#[derive(Clone, Debug)]
pub(crate) struct SqlCall {
    pub span: Span,
    pub line: u32,
    pub input: Input,
}
pub(crate) type OffsetLiteral = literal_projection::ProjectedLiteral<super::SqlOffsetFact>;
pub(crate) type TransformedLiteral =
    literal_projection::ProjectedLiteral<super::statements::SqlTransformedColumnUseFact>;
#[derive(Default)]
pub(crate) struct FileFacts {
    pub low_applications: Vec<(EmbeddedSqlOptions, String, usize)>,
    pub policy_projection: std::sync::OnceLock<statement_policy::Projections>,
    pub policy_direct: std::sync::OnceLock<statement_policy::direct::Literals>,
    pub recovered_raw: std::sync::OnceLock<literal_projection::recovered::RawStatements>,
    pub profiles: Vec<(EmbeddedSqlOptions, Vec<SqlCall>)>,
    pub member_imports: Vec<(usize, String)>,
    pub member_literals: FxHashMap<String, String>,
    pub ratchet_members: Vec<(Span, u32, Option<String>)>,
    pub literal_member_spans: Vec<Span>,
    pub initializer_members: Vec<(Span, u32)>,
    pub ratchet_call_inits: std::collections::BTreeMap<Span, Vec<Span>>,
    pub recovery: helper_recovery::FileModels,
    pub application_calls:
        std::collections::BTreeMap<helper_recovery::ApplicationKey, Vec<SqlCall>>,
    pub transformed_literals: std::sync::OnceLock<
        std::collections::BTreeMap<
            (Option<helper_recovery::ApplicationKey>, Span),
            TransformedLiteral,
        >,
    >,
    pub offset_literals: std::sync::OnceLock<
        std::collections::BTreeMap<(Option<helper_recovery::ApplicationKey>, Span), OffsetLiteral>,
    >,
    /// One SQL parse per recovered alternative, shared by low policy projections.
    pub recovered_statements: std::sync::OnceLock<literal_projection::RecoveredStatements>,
}
struct Call {
    span: Span,
    callee: Option<(Span, Vec<String>)>,
    input: Input,
    unproven_member: bool,
}
#[derive(Default)]
struct Syntax<'source> {
    source: &'source str,
    recovery_bindings: helper_recovery::lower::Bindings,
    recovery: helper_recovery::FileModels,
    template_binds: template_binds::TemplateBinds,
    safe_parameterized: FxHashSet<Span>,
    metadata: metadata::Metadata,
    targets: FxHashSet<Span>,
    namespace_targets: FxHashMap<Span, FxHashSet<String>>,
    typed_targets: FxHashSet<Span>,
    loose_query: bool,
    scoped_member_advisory: bool,
    member_builders: FxHashSet<Span>,
    non_query_objects: FxHashSet<Span>,
    member_literals: FxHashMap<Span, String>,
    ratchet_members: Option<Vec<(Span, Input)>>,
    ratchet_constant_aliases: FxHashMap<Span, Vec<Span>>,
    literal_member_spans: Vec<Span>,
    literal_bindings: FxHashSet<Span>,
    initializer_sql: FxHashSet<Span>,
    ratchet_constants: FxHashMap<Span, Vec<Input>>,
    ratchet_init_spans: FxHashMap<Span, Span>,
    recover_helpers: bool,
    detached_calls: FxHashSet<Span>,
    calls: Vec<Call>,
    constants: FxHashMap<Span, Input>,
    env_references: FxHashMap<String, Span>,
    namespace_members: FxHashMap<Span, String>,
    aliases: FxHashMap<Span, usize>,
    alias_initializers: FxHashMap<Span, usize>,
    choice_calls: FxHashSet<Span>,
    choice_uses: FxHashSet<Span>,
}
fn chain(expression: &Expression<'_>) -> Option<(Span, Vec<String>)> {
    match unwrap_ts_wrappers(expression) {
        Expression::Identifier(id) => Some((span(id.span), vec![id.name.to_string()])),
        Expression::StaticMemberExpression(value) => {
            let (root, mut parts) = chain(&value.object)?;
            parts.push(value.property.name.to_string());
            Some((root, parts))
        }
        Expression::ComputedMemberExpression(value) => {
            let Expression::StringLiteral(key) = unwrap_ts_wrappers(&value.expression) else {
                return None;
            };
            let (root, mut parts) = chain(&value.object)?;
            parts.push(crate::ast::js_literal(key).into_owned());
            Some((root, parts))
        }
        _ => None,
    }
}
mod choice;
mod constants;
pub(crate) mod helper_recovery;
mod input;
mod template_binds;
use input::input;
mod metadata;
mod syntax_walk;

struct Constants<'s, 'source> {
    wanted: &'s FxHashSet<Span>,
    syntax: &'s mut Syntax<'source>,
}

mod selection;
mod typed;
use selection::Selection;
mod project;
pub(crate) use project::collect_with_scopes;

mod invalid;
pub(crate) use invalid::collect_invalid;

pub(crate) mod plan;

#[cfg(test)]
pub(crate) mod tests;

#[cfg(test)]
mod metadata_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod runtime_span_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod template_bind_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod escape_site_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod low_max_bind_parity_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod detached_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod typed_computed_parameter_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod typed_transport_policy_tests;

/// Read only module-level constants from the shared AST. The import locator
/// decides which bindings are reachable from a selected member call.
pub(crate) fn provider_literals(program: &Program<'_>) -> FileFacts {
    use oxc_ast::ast::{Declaration, Statement};
    let mut facts = FileFacts::default();
    for statement in &program.body {
        let declaration = match statement {
            Statement::VariableDeclaration(vars) => vars,
            Statement::ExportDeclaration(export) => {
                let Declaration::VariableDeclaration(vars) = &export.declaration else {
                    continue;
                };
                vars
            }
            _ => continue,
        };
        if declaration.kind.is_const() {
            for var in &declaration.declarations {
                if let (BindingPattern::BindingIdentifier(id), Some(text)) =
                    (&var.id, var.init.as_ref().and_then(input::literal_sql))
                {
                    facts.member_literals.insert(id.name.to_string(), text);
                }
            }
        }
    }
    facts
}

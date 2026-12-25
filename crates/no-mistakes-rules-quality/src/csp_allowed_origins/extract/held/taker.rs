//! The step from a value to the code around it that takes it.
use no_mistakes_ts_facts::syntax_helpers::static_property_key_name;
use oxc_ast::ast::{AssignmentTarget, LogicalOperator};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic};
use oxc_span::{GetSpan, Span};
use oxc_syntax::symbol::SymbolId;

/// What takes a value.
pub(super) enum Taker {
    /// A new variable. It can hold the value as a property of an object.
    Variable(SymbolId),
    /// An assigned variable, or a named function that returns the value.
    Symbol(SymbolId),
    /// A function expression that returns the value.
    Function(NodeId),
    /// The property of an object literal, with its name when that can be read.
    Property(Option<String>),
    /// An object literal, parentheses or a type. The value stays what it is.
    Wrapper,
    /// Any other expression, such as a call.
    Expression,
    /// A test, which reads the value without sending it.
    Test,
    Unknown,
}

impl Taker {
    pub(super) fn of(semantic: &Semantic<'_>, node: NodeId) -> Self {
        let nodes = semantic.nodes();
        let span = nodes.kind(node).span();
        let parent = nodes.parent_id(node);
        match nodes.kind(parent) {
            kind if is_test(kind, span) => Self::Test,
            AstKind::VariableDeclarator(it) => it
                .id
                .get_binding_identifier()
                .map_or(Self::Unknown, |id| Self::Variable(id.symbol_id())),
            AstKind::AssignmentExpression(it) => {
                assigned_symbol(semantic, &it.left).map_or(Self::Unknown, Self::Symbol)
            }
            AstKind::ReturnStatement(_) => Self::returned(semantic, parent),
            AstKind::ObjectProperty(it)
                if it.shorthand || !it.key.span().contains_inclusive(span) =>
            {
                Self::Property(static_property_key_name(&it.key).map(|key| key.into_owned()))
            }
            AstKind::ObjectExpression(_)
            | AstKind::ParenthesizedExpression(_)
            | AstKind::TSAsExpression(_)
            | AstKind::TSSatisfiesExpression(_) => Self::Wrapper,
            kind if ends_expression(kind) => Self::Unknown,
            _ => Self::Expression,
        }
    }

    /// The function around a `return` statement.
    fn returned(semantic: &Semantic<'_>, statement: NodeId) -> Self {
        let nodes = semantic.nodes();
        let function = nodes
            .ancestor_ids(statement)
            .find(|id| nodes.kind(*id).is_function_like())
            .unwrap_or(statement);
        let name = match nodes.kind(function) {
            AstKind::Function(it) if it.is_declaration() => it.id.as_ref(),
            _ => None,
        };
        name.map_or(Self::Function(function), |id| Self::Symbol(id.symbol_id()))
    }
}

/// The variable that an assignment such as `policy = value` writes.
pub(super) fn assigned_symbol(
    semantic: &Semantic<'_>,
    target: &AssignmentTarget<'_>,
) -> Option<SymbolId> {
    let AssignmentTarget::AssignmentTargetIdentifier(identifier) = target else {
        return None;
    };
    let reference = identifier.reference_id.get()?;
    semantic.scoping().get_reference(reference).symbol_id()
}

/// Whether `kind` only tests the value at `span`.
fn is_test(kind: AstKind<'_>, span: Span) -> bool {
    match kind {
        AstKind::IfStatement(_) | AstKind::UnaryExpression(_) => true,
        AstKind::LogicalExpression(it) => {
            it.operator == LogicalOperator::And && it.left.span() == span
        }
        AstKind::ConditionalExpression(it) => it.test.span() == span,
        _ => false,
    }
}

/// Whether the value ends here without a taker that can be followed.
fn ends_expression(kind: AstKind<'_>) -> bool {
    kind.is_statement()
        || kind.is_module_declaration()
        || matches!(
            kind,
            AstKind::ObjectProperty(_)
                | AstKind::Program(_)
                | AstKind::FunctionBody(_)
                | AstKind::FormalParameter(_)
                | AstKind::Class(_)
        )
}

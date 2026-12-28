use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic};
use oxc_span::GetSpan;

// Match the execution site after expanding local calls, so a private helper
// reached from an exported wrapper belongs to that wrapper.
#[derive(Clone)]
pub struct Caller {
    pub binding: Option<String>,
    pub member: Option<String>,
    pub uncertain: bool,
}

pub(super) fn caller(semantic: &Semantic<'_>, id: NodeId, mut uncertain: bool) -> Caller {
    let nodes = semantic.nodes();
    let mut member = None;
    let mut binding = None;
    for node in std::iter::once(nodes.get_node(id)).chain(nodes.ancestors(id)) {
        let key = match node.kind() {
            AstKind::ObjectMethodProperty(method) => Some(&method.key),
            AstKind::ObjectProperty(property) => Some(&property.key),
            AstKind::MethodDefinition(method) => Some(&method.key),
            _ => None,
        };
        if let Some(key) = key {
            member = key
                .static_name()
                .and_then(|name| name.as_str().map(str::to_owned));
            uncertain |= member.is_none();
            continue;
        }
        match node.kind() {
            AstKind::Function(f) if f.is_declaration() => {
                binding = f.id.as_ref().map(|id| id.name.to_string());
                break;
            }
            AstKind::Function(_) | AstKind::ArrowFunctionExpression(_) if node.id() == id => {}
            AstKind::VariableDeclarator(v) => {
                binding = v.id.get_binding_identifier().map(|id| id.name.to_string());
                break;
            }
            AstKind::Class(class) => {
                binding = class.id.as_ref().map(|id| id.name.to_string());
                break;
            }
            AstKind::ObjectExpression(_)
            | AstKind::ClassBody(_)
            | AstKind::ParenthesizedExpression(_) => {}
            _ => break,
        }
    }
    Caller {
        binding,
        member,
        uncertain,
    }
}

pub(super) fn called_member(semantic: &Semantic<'_>, id: NodeId) -> Option<String> {
    let nodes = semantic.nodes();
    let mut span = nodes.get_node(id).span();
    for parent in nodes.ancestors(id) {
        match parent.kind() {
            AstKind::StaticMemberExpression(expr) if expr.object.span() == span => {
                return Some(expr.property.name.to_string());
            }
            AstKind::NewExpression(expr) if expr.callee.span() == span => span = expr.span,
            AstKind::ParenthesizedExpression(_) => span = parent.span(),
            _ => break,
        }
    }
    None
}

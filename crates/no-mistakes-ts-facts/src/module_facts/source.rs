use super::ModuleSpan;
use oxc_ast::{ast::Expression, AstKind};
use oxc_semantic::Semantic;
use oxc_span::GetSpan;
use serde::Serialize;

mod calls;
mod objects;
pub use objects::*;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

#[derive(Clone, Debug, Default, Serialize)]
pub struct SourceFacts {
    pub calls: Vec<SourceCall>,
    pub objects: Vec<SourceObject>,
    pub writes: Vec<SourceWrite>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceCall {
    pub span: ModuleSpan,
    pub callee: SourceExpression,
    pub arguments: Vec<SourceExpression>,
    pub initializer_binding_id: Option<usize>,
    pub optional: bool,
    pub may_be_skipped: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceWrite {
    pub span: ModuleSpan,
    pub binding_id: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct SourceExpression {
    pub span: ModuleSpan,
    #[serde(flatten)]
    pub value: SourceValue,
}

#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SourceValue {
    Identifier {
        name: String,
        binding_id: Option<usize>,
    },
    Member {
        property: Option<String>,
        object_span: ModuleSpan,
        object_binding_id: Option<usize>,
    },
    Object,
    Spread,
    Dynamic,
}

fn binding(expr: &Expression<'_>, semantic: &Semantic<'_>) -> Option<usize> {
    let Expression::Identifier(id) = expr.get_inner_expression() else {
        return None;
    };
    Some(
        semantic
            .scoping()
            .get_reference(id.reference_id.get()?)
            .symbol_id()?
            .index(),
    )
}

fn describe(expr: &Expression<'_>, semantic: &Semantic<'_>) -> SourceExpression {
    let inner = expr.get_inner_expression();
    let value = match inner {
        Expression::Identifier(id) => SourceValue::Identifier {
            name: id.name.to_string(),
            binding_id: binding(inner, semantic),
        },
        Expression::ObjectExpression(_) => SourceValue::Object,
        _ => match inner.as_member_expression() {
            Some(member) => SourceValue::Member {
                property: crate::ast::member_property_name(member).map(|name| name.into_owned()),
                object_span: member.object().span().into(),
                object_binding_id: binding(member.object(), semantic),
            },
            None => SourceValue::Dynamic,
        },
    };
    SourceExpression {
        span: inner.span().into(),
        value,
    }
}

impl SourceFacts {
    pub(super) fn record(&mut self, kind: AstKind<'_>, semantic: &Semantic<'_>) {
        match kind {
            AstKind::CallExpression(call) => {
                let initializer_binding_id = match semantic.nodes().parent_kind(call.node_id.get())
                {
                    AstKind::VariableDeclarator(decl) => decl
                        .id
                        .get_binding_identifier()
                        .and_then(|id| id.symbol_id.get())
                        .map(|id| id.index()),
                    _ => None,
                };
                self.calls.push(SourceCall {
                    span: call.span.into(),
                    callee: describe(&call.callee, semantic),
                    arguments: call
                        .arguments
                        .iter()
                        .map(|arg| match arg.as_expression() {
                            Some(expr) => describe(expr, semantic),
                            None => SourceExpression {
                                span: arg.span().into(),
                                value: SourceValue::Spread,
                            },
                        })
                        .collect(),
                    initializer_binding_id,
                    optional: call.optional,
                    may_be_skipped: calls::may_be_skipped(call, semantic),
                });
            }
            AstKind::ObjectExpression(obj) => self.objects.push(SourceObject::from(obj)),
            AstKind::IdentifierReference(id) => {
                if let Some(reference) = id.reference_id.get() {
                    let reference = semantic.scoping().get_reference(reference);
                    if let Some(symbol) = reference.symbol_id().filter(|_| reference.is_write()) {
                        self.writes.push(SourceWrite {
                            span: id.span.into(),
                            binding_id: symbol.index(),
                        });
                    }
                }
            }
            _ => {}
        }
    }
}

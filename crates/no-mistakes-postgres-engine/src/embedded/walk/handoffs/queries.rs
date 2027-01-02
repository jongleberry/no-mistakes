//! Only whole, immutable SQL strings. Never infer a builder's current text.
use super::Inputs;
use no_mistakes_ts_facts::ast::js_literal;
use oxc_ast::ast::{BindingIdentifier, CallExpression, Expression, ObjectPropertyKind, Statement};
use oxc_ast::AstKind;
use oxc_semantic::Semantic;
use oxc_span::{GetSpan, Span};

fn literal(value: &Expression<'_>) -> Option<String> {
    let Expression::StringLiteral(text) = value else {
        return None;
    };
    Some(js_literal(text).into_owned())
}

fn field(value: &Expression<'_>, key: &str) -> Option<String> {
    let Expression::ObjectExpression(object) = value else {
        return None;
    };
    let [ObjectPropertyKind::ObjectProperty(prop)] = object.properties.as_slice() else {
        return None;
    };
    if prop.key.is_computed() || key == "__proto__" || prop.key.static_name()?.as_str()? != key {
        return None;
    }
    literal(&prop.value)
}

fn common(
    args: &[&Expression<'_>],
    read: impl Fn(&Expression<'_>) -> Option<String>,
) -> Option<String> {
    let (first, rest) = args.split_first()?;
    let text = read(first)?;
    rest.iter()
        .all(|arg| read(arg).as_ref() == Some(&text))
        .then_some(text)
}

// A fresh record can only be read as an argument. Passing the record on,
// aliasing it, or using a member as a write target invalidates the proof.
fn member_reads(
    semantic: &Semantic<'_>,
    id: &BindingIdentifier<'_>,
) -> Option<Vec<(Span, String)>> {
    let nodes = semantic.nodes();
    semantic
        .scoping()
        .get_resolved_references(id.symbol_id.get()?)
        .map(|reference| {
            let parent = nodes.parent_id(reference.node_id());
            let AstKind::StaticMemberExpression(member) = nodes.kind(parent) else {
                return None;
            };
            let AstKind::CallExpression(call) = nodes.parent_kind(parent) else {
                return None;
            };
            if member.optional
                || call.optional
                || !call.arguments.iter().any(|arg| arg.span() == member.span)
            {
                return None;
            }
            Some((member.span, member.property.name.to_string()))
        })
        .collect()
}

impl Inputs {
    pub(super) fn query_parameter(
        &mut self,
        semantic: &Semantic<'_>,
        name: &BindingIdentifier<'_>,
        args: &[&Expression<'_>],
    ) {
        if let Some(text) = common(args, literal) {
            let Some(symbol) = name.symbol_id.get() else {
                return;
            };
            for reference in semantic.scoping().get_resolved_references(symbol) {
                self.text.insert(
                    semantic.nodes().kind(reference.node_id()).span(),
                    text.clone(),
                );
            }
        } else if let Some(reads) = member_reads(semantic, name) {
            for (span, key) in reads {
                if let Some(text) = common(args, |arg| field(arg, &key)) {
                    self.text.insert(span, text);
                }
            }
        }
    }

    pub(super) fn query_return(&mut self, body: &[Statement<'_>], calls: &[&CallExpression<'_>]) {
        let [Statement::ReturnStatement(ret)] = body else {
            return;
        };
        let Some(value) = &ret.argument else { return };
        // A direct return may forward an already proven parameter.
        if let Some(text) = literal(value).or_else(|| self.text.get(&value.span()).cloned()) {
            for call in calls {
                self.text.insert(call.span, text.clone());
            }
        }
    }
}

impl super::ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn recover_handoff(
        &self,
        call: &CallExpression<'_>,
        argument: Option<&Expression<'_>>,
        recovered: &mut crate::embedded::EmbeddedSqlCall,
    ) -> bool {
        if call.optional || recovered.sql_text.is_some() || !recovered.variants.is_empty() {
            return false;
        }
        let Some(text) = self
            .inputs
            .as_ref()
            .and_then(|inputs| inputs.text.get(&argument?.span()))
        else {
            return false;
        };
        recovered.declaration_line = None;
        recovered.sql_source_positions =
            crate::embedded::source_positions::pinned(text, recovered.line, None);
        recovered.sql_text = Some(text.clone());
        recovered.kind = crate::embedded::EmbeddedSqlKind::ImmutableLocal;
        true
    }
}

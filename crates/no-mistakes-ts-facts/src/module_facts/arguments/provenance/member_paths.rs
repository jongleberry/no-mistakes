use super::super::{ArgumentText, PathOrigin, PathProvenance, Projector};
use super::argument_source::ArgumentSource;
use super::call_args::MAX_ARGUMENTS;
use oxc_ast::ast::*;
use oxc_span::GetSpan;

pub(super) fn collect<'a>(
    projector: &mut Projector<'a, '_>,
    call: &CallExpression<'a>,
    source: &ArgumentSource<'_>,
    out: &mut PathProvenance,
) -> (Vec<(usize, String, PathOrigin)>, Vec<ArgumentText>) {
    let mut members = Vec::new();
    let mut texts = Vec::new();
    for index in 0..MAX_ARGUMENTS {
        let Some(expression) = projector.argument_expression(call, index) else {
            break;
        };
        let literal_texts = projector
            .argument_object(expression)
            .and_then(|object| literal_texts(source, index, object));
        let recorded_literal = literal_texts.is_some();
        texts.extend(literal_texts.into_iter().flatten());
        MemberPaths {
            recorded_literal,
            offset: call.span.start,
            index,
            out,
            source,
            texts: &mut texts,
            members: &mut members,
        }
        .collect(projector, expression, "", 0);
    }
    members.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
    texts.sort_by(|a, b| (&a.index, &a.property).cmp(&(&b.index, &b.property)));
    (members, texts)
}

struct MemberPaths<'o, 's> {
    recorded_literal: bool,
    source: &'o ArgumentSource<'s>,
    texts: &'o mut Vec<ArgumentText>,
    offset: u32,
    index: usize,
    out: &'o mut PathProvenance,
    members: &'o mut Vec<(usize, String, PathOrigin)>,
}

impl MemberPaths<'_, '_> {
    fn collect<'a>(
        &mut self,
        projector: &mut Projector<'a, '_>,
        expression: &Expression<'a>,
        prefix: &str,
        depth: usize,
    ) {
        if depth >= 8 {
            return;
        }
        let (paths, unknown) =
            projector.project_object(expression, depth, |origin, value| (origin, value));
        if !unknown {
            if prefix.is_empty() {
                self.out
                    .arg_closed_objects
                    .entry(self.offset)
                    .or_default()
                    .push(self.index);
            } else {
                self.out
                    .arg_closed_members
                    .entry(self.offset)
                    .or_default()
                    .push((self.index, prefix.to_owned()));
            }
        }
        let mut paths: Vec<_> = paths.into_iter().collect();
        paths.sort_by(|a, b| a.0.cmp(&b.0));
        for (key, (origin, initializer)) in paths {
            let key_path = if prefix.is_empty() {
                key.clone()
            } else {
                format!("{prefix}.{key}")
            };
            // Use the effective initializer, including an explicit property after a spread.
            if origin.param.is_some()
                && !origin.inexact_components
                && projector.forwarded_glob(initializer, 0)
            {
                self.out.literal_path_args.insert((
                    self.offset,
                    self.index,
                    Some(key_path.clone()),
                ));
            }
            self.members.push((self.index, key_path.clone(), origin));
            if let Some(value) = projector.member_initializer(expression, &key, depth + 1) {
                if self.index == 1 && key_path == "cwd" && literal_child(projector, value) {
                    self.out.literal_child_cwds.insert(self.offset);
                }
                if !prefix.is_empty() || !self.recorded_literal {
                    self.texts.push(super::call_args::argument_text(
                        self.source,
                        self.index,
                        Some(key_path.clone()),
                        value.span(),
                    ));
                }
                self.collect(projector, value, &key_path, depth + 1);
            }
        }
    }
}

fn literal_texts(
    source: &ArgumentSource<'_>,
    index: usize,
    object: &ObjectExpression<'_>,
) -> Option<Vec<ArgumentText>> {
    if object.properties.len() > 32 {
        return None;
    }
    let mut texts = crate::fx::FxHashMap::default();
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return None;
        };
        if property.key.is_computed() {
            return None;
        }
        if let Some(key) = crate::ast::property_key_name(&property.key) {
            let key = key.into_owned();
            texts.insert(
                key.clone(),
                super::call_args::argument_text(source, index, Some(key), property.value.span()),
            );
        }
    }
    Some(texts.into_values().collect())
}

// The path projection verifies the native binding and parameter origin.
// Retain the argument shape too, since an opaque middle part can disappear
// from the normalized components before a later literal suffix.
fn literal_child<'a>(projector: &mut Projector<'a, '_>, value: &Expression<'a>) -> bool {
    let Expression::CallExpression(call) = value.get_inner_expression() else {
        return false;
    };
    let join = match call.callee.get_inner_expression() {
        Expression::Identifier(id) => id.name == "join",
        Expression::StaticMemberExpression(member) => member.property.name == "join",
        _ => false,
    };
    join && call.arguments.len() > 1
        && matches!(
            call.arguments[0].as_expression(),
            Some(Expression::Identifier(id)) if projector.param_origin(id).is_some()
        )
        && call.arguments[1..].iter().all(|part| {
            let Some(Expression::StringLiteral(text)) = part.as_expression() else {
                return false;
            };
            let text = crate::ast::js_literal(text);
            !text.contains([':', '\\'])
                && text.split('/').all(|name| !matches!(name, "" | "." | ".."))
        })
}

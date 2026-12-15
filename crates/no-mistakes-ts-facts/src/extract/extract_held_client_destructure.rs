use oxc_ast::ast::{BindingPattern, Expression};

#[path = "extract_held_client_destructure_source.rs"]
mod source;
use source::{array_element_source, default_source, source_elements, writes_before, Source};

pub(super) struct ProjectedBinding<'a> {
    pub(super) name: String,
    pub(super) init: Option<&'a Expression<'a>>,
}

impl<'a> ProjectedBinding<'a> {
    fn new(name: String, source: Source<'a>) -> Self {
        let init = match source {
            Source::Expression(expr) => Some(expr),
            _ => None,
        };
        Self { name, init }
    }
}

#[path = "extract_held_client_destructure_assign.rs"]
mod assignment;

use super::extract_held_client_destructure_writes::bound_write_names;
pub(super) use assignment::{assignment_projections, unknown_assignment_projections};

pub(super) fn binding_projections<'a>(
    pattern: &'a BindingPattern<'a>,
    init: &'a Expression<'a>,
) -> Vec<ProjectedBinding<'a>> {
    let mut out = Vec::new();
    if let BindingPattern::BindingIdentifier(id) = pattern {
        out.push(ProjectedBinding::new(
            id.name.to_string(),
            Source::Expression(init),
        ));
    } else {
        let mut mutated: Vec<String> = pattern
            .get_binding_identifiers()
            .iter()
            .map(|id| id.name.to_string())
            .collect();
        mutated.extend(bound_write_names(init, pattern));
        binding_pattern(pattern, Source::Expression(init), &mutated, &mut out, &[]);
    }
    out
}

fn binding_pattern<'a>(
    pattern: &'a BindingPattern<'a>,
    source: Source<'a>,
    mutated: &[String],
    out: &mut Vec<ProjectedBinding<'a>>,
    inherited_writes: &[Vec<String>],
) {
    match pattern {
        BindingPattern::BindingIdentifier(id) => {
            out.push(ProjectedBinding::new(id.name.to_string(), source));
        }
        BindingPattern::AssignmentPattern(default) => {
            let source = match source {
                Source::Undefined => default_source(&default.right, mutated),
                present => present,
            };
            binding_pattern(&default.left, source, mutated, out, inherited_writes);
        }
        BindingPattern::ArrayPattern(array) => {
            let Some(elements) = source_elements(source, inherited_writes) else {
                invalidate_binding_pattern(pattern, out);
                return;
            };
            for (index, element) in array.elements.iter().enumerate() {
                let source = array_element_source(&elements, index);
                if matches!(source, Source::Unknown | Source::UnknownPosition) {
                    if let Some(pattern) = element.as_binding_pattern() {
                        invalidate_binding_pattern(pattern, out);
                    }
                    if matches!(source, Source::Unknown) {
                        continue;
                    }
                    for rest in array
                        .elements
                        .iter()
                        .skip(index + 1)
                        .filter_map(|element| element.as_binding_pattern())
                    {
                        invalidate_binding_pattern(rest, out);
                    }
                    break;
                }
                let Some(pattern) = element.as_binding_pattern() else {
                    continue;
                };
                let element_writes = writes_before(&elements, index);
                binding_pattern(pattern, source, mutated, out, &element_writes);
            }
            if let Some(rest) = &array.rest {
                invalidate_binding_pattern(&rest.argument, out);
            }
        }
        BindingPattern::ObjectPattern(_) => invalidate_binding_pattern(pattern, out),
    }
}

fn invalidate_binding_pattern<'a>(
    pattern: &'a BindingPattern<'a>,
    out: &mut Vec<ProjectedBinding<'a>>,
) {
    for id in pattern.get_binding_identifiers() {
        out.push(ProjectedBinding {
            name: id.name.to_string(),
            init: None,
        });
    }
}

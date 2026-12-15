use super::super::extract_binding_names::{
    assignment_target_maybe_default_names, assignment_target_names,
};
use super::super::extract_held_client_destructure_writes::assigned_write_names;
use super::{
    array_element_source, default_source, source_elements, writes_before, ProjectedBinding, Source,
};
use oxc_ast::ast::{AssignmentTarget, AssignmentTargetMaybeDefault, Expression};

pub(in crate::extract) fn assignment_projections<'a>(
    target: &'a AssignmentTarget<'a>,
    init: &'a Expression<'a>,
) -> Vec<ProjectedBinding<'a>> {
    let mut out = Vec::new();
    let mut mutated = assignment_target_names(target);
    mutated.extend(assigned_write_names(init, target));
    assignment_target(target, Source::Expression(init), &mutated, &mut out, &[]);
    out
}

pub(in crate::extract) fn unknown_assignment_projections<'a>(
    target: &'a AssignmentTarget<'a>,
) -> Vec<ProjectedBinding<'a>> {
    assignment_target_names(target)
        .into_iter()
        .map(|name| ProjectedBinding { name, init: None })
        .collect()
}

fn assignment_target<'a>(
    target: &'a AssignmentTarget<'a>,
    source: Source<'a>,
    mutated: &[String],
    out: &mut Vec<ProjectedBinding<'a>>,
    inherited_writes: &[Vec<String>],
) {
    match target {
        AssignmentTarget::AssignmentTargetIdentifier(id) => {
            out.push(ProjectedBinding::new(id.name.to_string(), source));
        }
        AssignmentTarget::ArrayAssignmentTarget(array) => {
            let Some(elements) = source_elements(source, inherited_writes) else {
                invalidate_assignment_target(target, out);
                return;
            };
            for (index, element) in array.elements.iter().enumerate() {
                let source = array_element_source(&elements, index);
                if matches!(source, Source::Unknown | Source::UnknownPosition) {
                    if let Some(target) = element.as_assignment_target_maybe_default() {
                        invalidate_assignment_maybe_target(target, out);
                    }
                    if matches!(source, Source::Unknown) {
                        continue;
                    }
                    for rest in array
                        .elements
                        .iter()
                        .skip(index + 1)
                        .filter_map(|element| element.as_assignment_target_maybe_default())
                    {
                        invalidate_assignment_maybe_target(rest, out);
                    }
                    break;
                }
                let Some(target) = element.as_assignment_target_maybe_default() else {
                    continue;
                };
                let element_writes = writes_before(&elements, index);
                assignment_maybe_target(target, source, mutated, out, &element_writes);
            }
            if let Some(rest) = &array.rest {
                invalidate_assignment_target(&rest.target, out);
            }
        }
        AssignmentTarget::ObjectAssignmentTarget(_) => invalidate_assignment_target(target, out),
        _ => invalidate_assignment_target(target, out),
    }
}

fn assignment_maybe_target<'a>(
    target: &'a AssignmentTargetMaybeDefault<'a>,
    source: Source<'a>,
    mutated: &[String],
    out: &mut Vec<ProjectedBinding<'a>>,
    inherited_writes: &[Vec<String>],
) {
    match target {
        AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(default) => {
            let source = match source {
                Source::Undefined => default_source(&default.init, mutated),
                present => present,
            };
            assignment_target(&default.binding, source, mutated, out, inherited_writes);
        }
        _ => {
            if let Some(target) = target.as_assignment_target() {
                assignment_target(target, source, mutated, out, inherited_writes);
            }
        }
    }
}

fn invalidate_assignment_target<'a>(
    target: &'a AssignmentTarget<'a>,
    out: &mut Vec<ProjectedBinding<'a>>,
) {
    for name in assignment_target_names(target) {
        out.push(ProjectedBinding { name, init: None });
    }
}

fn invalidate_assignment_maybe_target<'a>(
    target: &'a AssignmentTargetMaybeDefault<'a>,
    out: &mut Vec<ProjectedBinding<'a>>,
) {
    for name in assignment_target_maybe_default_names(target) {
        out.push(ProjectedBinding { name, init: None });
    }
}

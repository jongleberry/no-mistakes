//! The steps of a composite action.

use super::run_defaults::mapping_get;
use crate::yaml_document::Document;
use serde_yaml::Value;

pub(crate) fn composite_steps<'a>(
    root: &'a serde_yaml::Mapping,
    document: &'a Document,
    root_id: Option<usize>,
) -> Option<(&'a [Value], Option<&'a [usize]>)> {
    let runs = mapping_get(root, "runs").and_then(Value::as_mapping)?;
    if !mapping_get(runs, "using")
        .and_then(Value::as_str)
        .is_some_and(|u| u.eq_ignore_ascii_case("composite"))
    {
        return None;
    }
    let steps = mapping_get(runs, "steps").and_then(Value::as_sequence)?;
    let steps_seq = root_id
        .and_then(|id| document.field(id, "runs"))
        .and_then(|id| document.field(id, "steps"))
        .and_then(|id| document.sequence(id));
    Some((steps, steps_seq))
}

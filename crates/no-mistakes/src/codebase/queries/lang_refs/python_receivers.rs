use super::{kind::Frontend, view::View};
use crate::codebase::lang_frontends::{
    python_method_matches, python_method_target, PythonMethodMatches, PythonMethodTarget,
};

pub(super) fn method_matches(
    view: &View,
    name: &str,
) -> Option<(PythonMethodTarget, PythonMethodMatches)> {
    if view.frontend() != Frontend::Python {
        return None;
    }
    let super::view::Facts::Lang(facts, project, _) = &view.facts else {
        return None;
    };
    let facts = project(facts);
    let target = python_method_target(facts, &view.abs_file, name)?;
    let matches = python_method_matches(facts, &target);
    Some((target, matches))
}

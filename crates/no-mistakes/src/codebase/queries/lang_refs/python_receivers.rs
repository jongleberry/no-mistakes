use super::{kind::Frontend, view::View};
use crate::codebase::lang_frontends::{
    python_method_target, PythonMethodMatches, PythonMethodTarget,
};

pub(super) fn method_matches(
    view: &View,
    name: &str,
) -> Option<(PythonMethodTarget, std::sync::Arc<PythonMethodMatches>)> {
    if view.frontend() != Frontend::Python {
        return None;
    }
    let super::view::Facts::Lang(facts, project, _) = &view.facts else {
        return None;
    };
    let facts = project(facts);
    let target = python_method_target(facts, &view.abs_file, name)?;
    let matches = view.python.borrow_mut().resolve(facts, &target);
    Some((target, matches))
}

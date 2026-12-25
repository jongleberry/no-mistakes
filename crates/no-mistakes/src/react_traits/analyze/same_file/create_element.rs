//! `createElement(Loader)`, which renders what `<Loader />` renders.

use super::SameFile;
use crate::codebase::ts_source::facts::react_analysis::component::RenderedChild;
use oxc_ast::ast::{CallExpression, Expression};

impl SameFile<'_> {
    /// The child of a React `createElement` call, and the name it was written with.
    pub(crate) fn created(&self, call: &CallExpression<'_>) -> Option<(String, RenderedChild)> {
        let from_react = |name: &str| {
            self.imports
                .get(name)
                .filter(|entry| entry.module.as_os_str() == "react")
                .map(|entry| entry.exported_name.as_str())
        };
        let is_react = match &call.callee {
            Expression::Identifier(id) => from_react(&id.name) == Some("createElement"),
            Expression::StaticMemberExpression(member) => {
                member.property.name == "createElement"
                    && matches!(&member.object, Expression::Identifier(object)
                        if object.name == "React"
                            || matches!(from_react(&object.name), Some("default" | "*")))
            }
            _ => false,
        };
        if !is_react {
            return None;
        }
        self.reference(call.arguments.first()?.as_expression()?)
    }
}

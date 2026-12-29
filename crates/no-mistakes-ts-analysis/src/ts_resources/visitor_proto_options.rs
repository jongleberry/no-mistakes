use super::{ResourcePath, ResourcePathBase, ResourceVisitor};
use oxc_ast::ast::{Argument, Expression, ObjectPropertyKind};
use std::sync::Arc;

impl ResourceVisitor<'_> {
    // None means the search order is unknown. A partial list could incorrectly
    // credit a later directory when an earlier one shadows its file.
    pub(super) fn proto_search_base(
        &self,
        options: Option<&Argument<'_>>,
    ) -> Option<ResourcePathBase> {
        let Some(options) = options else {
            return Some(ResourcePathBase::AnalysisRoot);
        };
        let Expression::ObjectExpression(object) = options.as_expression()?.without_parentheses()
        else {
            return None;
        };
        let mut base = ResourcePathBase::AnalysisRoot;
        for property in &object.properties {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                return None;
            };
            if no_mistakes_ts_facts::ast::property_key_name(&property.key)?.as_ref()
                == "includeDirs"
            {
                let Expression::ArrayExpression(array) = property.value.without_parentheses()
                else {
                    return None;
                };
                let dirs = array
                    .elements
                    .iter()
                    .map(|item| self.proto_directory(item.as_expression()?))
                    .collect::<Option<Vec<_>>>()?;
                base = if dirs.is_empty() {
                    ResourcePathBase::AnalysisRoot
                } else {
                    ResourcePathBase::IncludeDirs(Arc::from(dirs))
                };
            }
        }
        Some(base)
    }

    fn proto_directory(&self, expr: &Expression<'_>) -> Option<ResourcePath> {
        let expr = expr.without_parentheses();
        if matches!(expr, Expression::Identifier(id) if id.name == "__dirname" && !self.is_shadowed("__dirname"))
            || matches!(expr, Expression::StaticMemberExpression(member)
                if member.property.name == "dirname" && matches!(member.object, Expression::ImportMeta(_)))
        {
            return Some(ResourcePath {
                value: ".".into(),
                base: ResourcePathBase::SourceModule,
            });
        }
        if let Some(mut value) = self.joined_path(expr) {
            value.truncate(value.trim_end_matches('/').len());
            return Some(ResourcePath {
                value,
                base: ResourcePathBase::SourceModule,
            });
        }
        self.static_proto_path(expr)
    }
}

use super::super::PathValueKind;
use super::file_urls::meta_property;
use super::file_urls::ModuleFileKind;
use super::{PathAnchor, PathOrigin, Projector};
use oxc_ast::ast::{Argument, CallExpression, Expression};

impl<'a> Projector<'a, '_> {
    pub(super) fn dirname_call(&mut self, call: &CallExpression<'a>, depth: usize) -> PathOrigin {
        let callee = call.callee.get_inner_expression();
        let Some(Some(inner)) = call.arguments.iter().map(Argument::as_expression).next() else {
            return PathOrigin::unknown();
        };
        let mut origin = self.origin(inner, depth + 1);
        let native = self.node_path_helper(callee, "dirname", &call.arguments);
        if native {
            match self.module_file_reference(inner, depth + 1) {
                Some(ModuleFileKind::Native) => return PathOrigin::anchored(PathAnchor::Module),
                Some(ModuleFileKind::Url) => return PathOrigin::unknown(),
                None => {}
            }
        }
        if !native || self.dirname_has_lexical_dot(inner, depth) {
            origin.mark_inexact();
        }
        let converted_directory =
            origin.trailing_path_separator && self.exact_file_url_conversion(inner, depth + 1);
        if native
            && origin.anchor == PathAnchor::Module
            && !origin.inexact_components
            && !origin.dynamic
            && origin.segments.iter().all(|part| part == "..")
            && (converted_directory || self.dirname_directory_reference(inner, depth + 1))
        {
            origin.segments.push("..".into());
            return origin.with_value_kind(PathValueKind::Scalar);
        }
        origin.parent(native).with_value_kind(PathValueKind::Scalar)
    }

    fn exact_file_url_conversion(&mut self, expression: &Expression<'a>, depth: usize) -> bool {
        if depth >= 16 {
            return false;
        }
        match expression.get_inner_expression() {
            Expression::Identifier(id) => self
                .const_init(id)
                .is_some_and(|init| self.exact_file_url_conversion(init, depth + 1)),
            Expression::CallExpression(call) => {
                let [argument] = call.arguments.as_slice() else {
                    return false;
                };
                argument
                    .as_expression()
                    .is_some_and(|input| self.exact_url_conversion(call, "fileURLToPath", input))
            }
            _ => false,
        }
    }

    fn module_url_dirname_chain(&mut self, expression: &Expression<'a>, depth: usize) -> bool {
        if depth >= 16 {
            return false;
        }
        let Some(input) = self.path_input(expression, depth) else {
            return false;
        };
        if meta_property(input, "url") && self.module_meta_paths_stable() {
            return true;
        }
        let Expression::CallExpression(call) = input else {
            return false;
        };
        let [argument] = call.arguments.as_slice() else {
            return false;
        };
        let callee = call.callee.get_inner_expression();
        let dirname = matches!(callee, Expression::Identifier(id) if id.name == "dirname")
            || matches!(callee, Expression::StaticMemberExpression(member) if member.property.name == "dirname");
        if !dirname || !self.node_path_helper(callee, "dirname", &call.arguments) {
            return false;
        }
        argument
            .as_expression()
            .is_some_and(|argument| self.module_url_dirname_chain(argument, depth + 1))
    }

    // Node dirname preserves the file: scheme. Only conversion makes that
    // directory usable as a filesystem anchor.
    pub(super) fn module_directory(
        &mut self,
        call: &CallExpression<'a>,
        name: &str,
        inner: &Expression<'a>,
        depth: usize,
    ) -> Option<PathOrigin> {
        if name != "fileURLToPath" || !self.node_url_conversion(call, name) {
            return None;
        }
        let input = self.path_input(inner, depth)?;
        if !self.module_url_dirname_chain(input, depth)
            || !matches!(input, Expression::CallExpression(_))
        {
            return None;
        }
        let mut origin = PathOrigin::anchored(PathAnchor::Module);
        origin.mark_inexact();
        Some(origin)
    }

    fn dirname_directory_reference(&mut self, expression: &Expression<'a>, depth: usize) -> bool {
        if depth >= 16 {
            return false;
        }
        match expression.get_inner_expression() {
            Expression::Identifier(id) => {
                if id.name == "__dirname" && self.binding_symbol(id).is_none() {
                    return self.commonjs_paths_stable();
                }
                self.const_init(id)
                    .is_some_and(|init| self.dirname_directory_reference(init, depth + 1))
            }
            Expression::StaticMemberExpression(member) => {
                matches!(&member.object, Expression::ImportMeta(_))
                    && member.property.name == "dirname"
                    && self.module_meta_paths_stable()
            }
            Expression::CallExpression(call) => {
                let [argument] = call.arguments.as_slice() else {
                    return false;
                };
                let callee = call.callee.get_inner_expression();
                let dirname_name = match callee {
                    Expression::Identifier(_) => true,
                    Expression::StaticMemberExpression(member) => member.property.name == "dirname",
                    _ => false,
                };
                if !dirname_name || !self.node_path_helper(callee, "dirname", &call.arguments) {
                    return false;
                }
                argument.as_expression().is_some_and(|argument| {
                    matches!(
                        self.module_file_reference(argument, depth + 1),
                        Some(ModuleFileKind::Native)
                    ) || self.dirname_directory_reference(argument, depth + 1)
                })
            }
            _ => false,
        }
    }

    fn dirname_has_lexical_dot(&mut self, inner: &Expression<'a>, depth: usize) -> bool {
        // Node removes the final lexical component before normalizing the path.
        if depth >= 16 {
            return true;
        }
        if let Expression::Identifier(id) = inner.get_inner_expression() {
            if let Some(init) = self.const_init(id) {
                return self.dirname_has_lexical_dot(init, depth + 1);
            }
        }
        let path = self.path_text(inner, depth + 1).or_else(|| {
            // A module anchor has no constant text, but its tail can still end in a dot.
            let Expression::TemplateLiteral(template) = inner.get_inner_expression() else {
                return None;
            };
            self.template_text(template, depth + 1, true)
        });
        path.is_some_and(|path| {
            matches!(
                path.trim_end_matches(['/', '\\'])
                    .rsplit(['/', '\\'])
                    .next(),
                Some("." | "..")
            )
        })
    }
}

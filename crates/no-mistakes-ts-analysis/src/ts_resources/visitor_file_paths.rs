use super::bindings::Binding;
use super::paths::static_string;
use super::{ResourceCallKind, ResourcePath, ResourcePathBase, ResourceVisitor};
use no_mistakes_ts_facts::ast::template_quasi_text;
use oxc_ast::ast::{Argument, BindingPattern, Expression, VariableDeclarator};

pub(super) enum FilePath {
    Known(ResourcePath),
    Parameter(u32, usize, ResourcePath),
}

impl ResourceVisitor<'_> {
    pub(super) fn bind_file_base(&mut self, declaration: &VariableDeclarator<'_>) {
        let (BindingPattern::BindingIdentifier(id), Some(Expression::CallExpression(call))) =
            (&declaration.id, &declaration.init)
        else {
            return;
        };
        let [Argument::NewExpression(url)] = call.arguments.as_slice() else {
            return;
        };
        if self.node_binding(&call.callee) != Some(Binding::FileUrlToPath) {
            return;
        }
        let Some(path) = self.static_new_module_url(url) else {
            return;
        };
        if !valid_segment(&path.value) {
            return;
        }
        let index = self.file_bases.len();
        self.file_bases.push(path.value);
        self.declare_binding(id.name.as_str(), Some(Binding::FileBase(index)));
    }

    fn file_base(&self, expr: &Expression<'_>) -> Option<&str> {
        let Expression::Identifier(id) = expr else {
            return None;
        };
        let Binding::FileBase(index) = self.binding(id.name.as_str())? else {
            return None;
        };
        Some(&self.file_bases[index])
    }

    pub(super) fn read_path(&self, arg: &Argument<'_>, kind: ResourceCallKind) -> Option<FilePath> {
        if let Some(path) = self.static_resource_path(arg) {
            return Some(FilePath::Known(path));
        }
        if !matches!(
            kind,
            ResourceCallKind::ReadFile | ResourceCallKind::ReadFileSync
        ) {
            return None;
        }
        match arg {
            Argument::Identifier(id) => {
                let Binding::FileParameter(index, position) = self.binding(id.name.as_str())?
                else {
                    return None;
                };
                Some(FilePath::Parameter(
                    index,
                    position,
                    ResourcePath {
                        value: String::new(),
                        base: ResourcePathBase::AnalysisRoot,
                    },
                ))
            }
            Argument::TemplateLiteral(template) => self.template_path(template),
            Argument::CallExpression(call)
                if self.node_binding(&call.callee) == Some(Binding::DirectoryPath) =>
            {
                self.joined_file_path(call)
            }
            _ => None,
        }
    }

    fn file_segment(
        &self,
        base: &str,
        suffix: &str,
        parameter: Option<&Expression<'_>>,
    ) -> Option<FilePath> {
        let path = ResourcePath {
            value: format!(
                "{}/{}",
                base.trim_end_matches('/'),
                suffix.trim_start_matches('/')
            ),
            base: ResourcePathBase::SourceModule,
        };
        match parameter {
            None => Some(FilePath::Known(path)),
            Some(Expression::Identifier(id)) => {
                let Binding::FileParameter(index, position) = self.binding(id.name.as_str())?
                else {
                    return None;
                };
                Some(FilePath::Parameter(index, position, path))
            }
            _ => None,
        }
    }

    fn template_path(&self, template: &oxc_ast::ast::TemplateLiteral<'_>) -> Option<FilePath> {
        let (first, rest) = template.expressions.split_first()?;
        let base = self.file_base(first)?;
        let parts = &template.quasis;
        if !template_quasi_text(&parts[0]).is_empty() {
            return None;
        }
        let suffix = template_quasi_text(&parts[1]);
        if !suffix.starts_with('/') && !base.ends_with('/') {
            return None;
        }
        let parameter = match rest {
            [] => None,
            [expr]
                if template_quasi_text(&parts[2]).is_empty()
                    && (suffix.ends_with('/') || suffix.is_empty()) =>
            {
                Some(expr)
            }
            _ => return None,
        };
        self.file_segment(base, &suffix, parameter)
    }

    fn joined_file_path(&self, call: &oxc_ast::ast::CallExpression<'_>) -> Option<FilePath> {
        let (first, parts) = call.arguments.split_first()?;
        let base = self.file_base(first.as_expression()?)?;
        let mut suffix = String::new();
        let mut parameter = None;
        for part in parts {
            if parameter.is_some() {
                return None;
            }
            if let Some(value) = static_string(part) {
                if !valid_segment(&value) {
                    return None;
                }
                suffix.push('/');
                suffix.push_str(&value);
            } else {
                parameter = Some(part.as_expression()?);
            }
        }
        self.file_segment(base, &suffix, parameter)
    }
}

pub(super) fn valid_segment(value: &str) -> bool {
    !value.is_empty() && !value.starts_with('/') && !value.contains([':', '\\'])
}

use super::glob_evidence::CwdError;
use super::{PathOrigin, Projector};
use oxc_ast::ast::{CallExpression, Expression};

impl<'a> Projector<'a, '_> {
    // Bun separates the pattern (constructor) from the optional directory
    // (scan). Keep both so a parent step can undo a fixture boundary.
    pub(in super::super) fn bun_scan_path(
        &mut self,
        call: &CallExpression<'a>,
        glob: &oxc_ast::ast::NewExpression<'a>,
    ) -> PathOrigin {
        let Some(pattern) = glob.arguments.first().and_then(|arg| arg.as_expression()) else {
            return PathOrigin::unknown();
        };
        let pattern = self.origin(pattern, 0);
        let cwd = match self.expanded_argument(call, 0) {
            Some(None) => Ok(None),
            Some(Some(arg)) => self.bun_directory(arg),
            None => Err(CwdError::Unknown),
        };
        super::glob_evidence::apply_glob_cwd(pattern, cwd)
    }

    fn bun_directory(&mut self, arg: &Expression<'a>) -> Result<Option<PathOrigin>, CwdError> {
        let value = arg.get_inner_expression();
        let kind = match value {
            Expression::Identifier(id) => self
                .const_init(id)
                .map(Expression::get_inner_expression)
                .unwrap_or(value),
            other => other,
        };
        if matches!(kind, Expression::ObjectExpression(_)) {
            return self.cwd_option(arg, false);
        }
        let mut directory = self.origin(arg, 0);
        directory.clear_glob_syntax();
        Ok(Some(directory))
    }

    pub(super) fn glob_cwd(
        &mut self,
        call: &CallExpression<'a>,
        array: bool,
    ) -> Result<Option<PathOrigin>, CwdError> {
        // `glob(pattern, { cwd })` resolves the pattern against `cwd`; options this
        // pass cannot read leave a relative pattern with an unknown base.
        let options = match self.expanded_argument(call, 1) {
            Some(Some(options)) => options,
            Some(None) => return Ok(None),
            None => return Err(CwdError::Inexact),
        };
        if matches!(options.get_inner_expression(), Expression::Identifier(id)
            if id.name == "undefined" && self.binding_symbol(id).is_none())
        {
            return Ok(None);
        }
        let kind = match options.get_inner_expression() {
            Expression::Identifier(id) => self
                .const_init(id)
                .map(Expression::get_inner_expression)
                .unwrap_or(options.get_inner_expression()),
            other => other,
        };
        if !matches!(
            kind,
            Expression::ObjectExpression(_) | Expression::Identifier(_)
        ) {
            return Err(CwdError::Inexact);
        }
        self.cwd_option(options, array)
    }

    fn cwd_option(
        &mut self,
        options: &Expression<'a>,
        array: bool,
    ) -> Result<Option<PathOrigin>, CwdError> {
        let (mut paths, unknown) = self.project_object(options, 0, |origin, value| (origin, value));
        match paths.remove("cwd") {
            Some((ref cwd, value)) if array && !self.array_cwd(value, cwd) => {
                Err(CwdError::Unknown)
            }
            Some((mut cwd, _)) => {
                cwd.clear_glob_syntax();
                Ok(Some(cwd))
            }
            None if unknown => Err(CwdError::Unknown),
            None => Ok(None),
        }
    }
}

use super::glob_evidence::CwdError;
use super::{PathOrigin, Projector};
use oxc_ast::ast::{CallExpression, Expression};

impl<'a> Projector<'a, '_> {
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

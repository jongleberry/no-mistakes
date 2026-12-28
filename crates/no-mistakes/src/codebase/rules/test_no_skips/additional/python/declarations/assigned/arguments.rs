use super::{Candidate, Expr, Reader, Scope};
use ruff_python_ast::ExprCall;

impl Scope<'_, '_> {
    // A literal option cannot supply a competing test body. A mark called
    // with settings, however, may be a factory rather than a decorator.
    pub(super) fn argument<'a>(
        &self,
        reader: &mut Reader,
        call: &'a ExprCall,
        target: &str,
    ) -> Option<&'a Expr> {
        let args = &call.arguments;
        if let [arg] = args.args.as_ref() {
            if args.keywords.is_empty() {
                return Some(arg);
            }
        }
        let mut inputs = args
            .args
            .iter()
            .chain(args.keywords.iter().map(|kw| &kw.value))
            .filter(|arg| !arg.is_literal_expr());
        let input = inputs.next()?;
        let test = |arg: &Expr| {
            arg.as_name_expr()
                .and_then(|n| self.last.get(n.id.as_str()))
                .is_some_and(|decl| decl.candidate == Candidate::Test)
        };
        if test(input)
            && input.as_name_expr().is_some_and(|n| n.id == target)
            && inputs.clone().next().is_none()
            && !super::super::super::marks::is_decorator(&reader.name(&call.func))
        {
            return Some(input);
        }
        if (target.starts_with("test") || target.starts_with("Test"))
            && (test(input) || inputs.any(test))
            && !self
                .last
                .get(target)
                .is_some_and(|d| d.candidate == Candidate::Test)
        {
            reader.assignment_gap(call);
        }
        None
    }
}

impl Reader<'_> {
    pub(super) fn assignment_gap(&mut self, value: &impl ruff_text_size::Ranged) {
        let line = self.line(value);
        self.cases.skip_gaps.insert(
            line,
            "Cannot resolve the assigned test mark. Apply the decorator directly.",
        );
        self.cases.body_gaps.insert(
            line,
            "Cannot resolve the assigned test body. Apply the decorator directly.",
        );
    }
}

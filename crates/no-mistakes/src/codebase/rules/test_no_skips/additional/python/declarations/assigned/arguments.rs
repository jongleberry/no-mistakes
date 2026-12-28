use super::{Candidate, Expr, Reader, Scope};
use ruff_python_ast::ExprCall;

#[derive(Clone, Copy)]
pub(super) struct Targets<'a>(pub(super) &'a [Expr]);

impl<'a> Targets<'a> {
    pub(super) fn names(self) -> impl Iterator<Item = &'a str> {
        self.0
            .iter()
            .filter_map(Expr::as_name_expr)
            .map(|n| n.id.as_str())
    }

    pub(super) fn contains(self, source: &str) -> bool {
        self.names().any(|name| name == source)
    }

    pub(super) fn test_alias(self, source: &str) -> bool {
        self.names()
            .any(|name| name != source && (name.starts_with("test") || name.starts_with("Test")))
    }
}

impl Scope<'_, '_> {
    // A literal option cannot supply a competing test body. A mark called
    // with settings, however, may be a factory rather than a decorator.
    pub(super) fn argument<'a>(
        &self,
        reader: &mut Reader,
        call: &'a ExprCall,
        targets: Targets,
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
            && input
                .as_name_expr()
                .is_some_and(|n| targets.contains(&n.id))
            && inputs.clone().next().is_none()
            && !super::super::super::marks::is_decorator(&reader.name(&call.func))
        {
            return Some(input);
        }
        if (test(input) || inputs.any(test))
            && targets.names().any(|name| {
                (name.starts_with("test") || name.starts_with("Test"))
                    && !self
                        .last
                        .get(name)
                        .is_some_and(|d| d.candidate == Candidate::Test)
            })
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

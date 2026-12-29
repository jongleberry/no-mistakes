use super::{Candidate, Expr, Reader, Scope, Stmt};
use ruff_python_ast::ExprCall;

pub(super) struct Targets<'a> {
    pub(super) items: &'a [Expr],
    pub(super) gap: Option<usize>,
}

pub(in super::super) fn test_name(name: &str) -> bool {
    name.starts_with("test") || name.starts_with("Test")
}

impl<'a> Targets<'a> {
    pub(super) fn names(&self) -> impl Iterator<Item = &'a str> {
        self.items
            .iter()
            .filter_map(Expr::as_name_expr)
            .map(|n| n.id.as_str())
    }

    pub(super) fn contains(&self, source: &str) -> bool {
        self.names().any(|name| name == source)
    }

    pub(super) fn test_alias(&self, source: &str) -> bool {
        self.names().any(|name| name != source && test_name(name))
    }
}

impl Scope<'_, '_> {
    // A literal option cannot supply a competing test body. A mark called
    // with settings, however, may be a factory rather than a decorator.
    pub(super) fn argument<'a>(
        &self,
        reader: &mut Reader,
        call: &'a ExprCall,
        targets: &mut Targets,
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
        let function = |arg: &Expr| {
            arg.as_name_expr()
                .and_then(|n| self.last.get(n.id.as_str()))
                .is_some_and(|decl| {
                    matches!(decl.stmt, Stmt::FunctionDef(_)) || decl.candidate == Candidate::Test
                })
        };
        if (function(input) || inputs.any(function))
            && targets.names().any(|name| {
                test_name(name)
                    && !self
                        .last
                        .get(name)
                        .is_some_and(|d| d.candidate == Candidate::Test)
            })
        {
            targets.gap = Some(reader.line(call));
        }
        None
    }
}

impl Reader<'_> {
    pub(in super::super) fn assignment_gap(&mut self, line: usize) {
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

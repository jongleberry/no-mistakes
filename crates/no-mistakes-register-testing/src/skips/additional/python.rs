use super::{native, AllowKind, Cases};
use ruff_python_ast::visitor::Visitor;
mod branches;
mod calls;
mod classes;
mod declarations;
mod expressions;
mod imports;
mod index;
pub(super) use index::Index;
mod lineage;
mod marks;
mod projection;
pub(super) use projection::Projection;
use std::path::PathBuf;
mod suite_marks;
mod tokens;
use ruff_python_ast::{Expr, ModModule, Stmt, StmtFunctionDef};
use ruff_text_size::Ranged;
use std::cell::OnceCell;
use std::collections::BTreeMap;

struct Reader<'a> {
    index: &'a Index,
    package: &'a str,
    source: &'a str,
    tokens: OnceCell<tokens::Tokens>,
    starts: OnceCell<Vec<usize>>,
    imports: BTreeMap<String, String>,
    cases: Cases,
    collect_bodies: bool,
    guarded: bool,
    unittest: bool,
    in_function: bool,
}

impl<'a> Reader<'a> {
    fn new(
        source: &'a str,
        index: &'a Index,
        path: &std::path::Path,
        collect_bodies: bool,
    ) -> Self {
        Self::with_package(source, index, index.package(path), collect_bodies)
    }

    fn with_package(
        source: &'a str,
        index: &'a Index,
        package: &'a str,
        collect_bodies: bool,
    ) -> Self {
        Self {
            index,
            package,
            source,
            tokens: OnceCell::new(),
            starts: OnceCell::new(),
            imports: BTreeMap::new(),
            cases: Cases::default(),
            collect_bodies,
            guarded: false,
            unittest: false,
            in_function: false,
        }
    }

    fn starts(&self) -> &[usize] {
        self.starts.get_or_init(|| {
            std::iter::once(0)
                .chain(self.source.match_indices('\n').map(|(i, _)| i + 1))
                .collect()
        })
    }
}
pub(super) fn collect(
    module: &ModModule,
    source: &str,
    index: &Index,
    path: &std::path::Path,
    collect_bodies: bool,
) -> (Vec<(PathBuf, Cases)>, usize) {
    if imports::excluded(&module.body) == Some(true) {
        return (Vec::new(), 0);
    }
    let mut reader = Reader::new(source, index, path, collect_bodies);
    // A module mark also applies to tests defined before the assignment.
    let parametrized = reader.suite_marks(&module.body);
    let globals = std::mem::take(&mut reader.imports);
    let mut classes = lineage::Classes::new(index, path);
    reader.visit_body(&module.body);
    reader.imports.clear();
    for (_, decl) in reader.declarations(&module.body, &mut classes, None) {
        if reader.ambiguous(&decl) {
            continue;
        }
        reader.guarded = decl.guard.is_some();
        reader.imports = decl.bindings;
        if let Some(lineage) = decl.lineage {
            reader.class(&lineage, &mut classes, parametrized, &globals);
            continue;
        }
        match decl.stmt {
            Stmt::FunctionDef(f) if decl.candidate == declarations::Candidate::Hook => {
                reader.visit_calls(f, &globals);
            }
            Stmt::FunctionDef(f) if decl.candidate == declarations::Candidate::Test => {
                let params = parametrized | decl.assigned.apply(&mut reader);
                reader.function(f, params, &globals, None);
            }
            _ => {}
        }
    }
    let lexed = classes.lexed + usize::from(reader.tokens.get().is_some());
    classes.output.push((path.to_owned(), reader.cases));
    (classes.output, lexed)
}

impl Reader<'_> {
    fn line(&self, node: &impl Ranged) -> usize {
        self.starts()
            .partition_point(|i| *i <= node.start().to_usize())
    }

    fn name(&self, expr: &Expr) -> String {
        match expr {
            Expr::Call(c) => self.name(&c.func),
            Expr::Name(n) => self.imports.get(n.id.as_str()).cloned().unwrap_or_default(),
            Expr::Attribute(a) => format!("{}.{}", self.name(&a.value), a.attr),
            _ => String::new(),
        }
    }

    fn is_fixture(&self, f: &StmtFunctionDef) -> bool {
        f.decorator_list
            .iter()
            .any(|d| self.name(&d.expression) == "pytest.fixture")
    }

    fn function(
        &mut self,
        f: &StmtFunctionDef,
        mut params: bool,
        globals: &BTreeMap<String, String>,
        suite: Option<(&std::path::Path, u32)>,
    ) {
        for d in &f.decorator_list {
            params |= self.mark(&d.expression, false);
        }
        self.visit_calls(f, globals);
        if !self.collect_bodies || params {
            return;
        }
        let statements: Vec<_> = f
            .body
            .iter()
            .enumerate()
            .filter(|(i, s)| {
                !matches!(s, Stmt::Pass(_))
                    && !(*i == 0 && matches!(s,Stmt::Expr(e) if e.value.is_string_literal_expr()))
            })
            .map(|(_, s)| s)
            .collect();
        if let (Some(first), Some(last)) = (statements.first(), statements.last()) {
            let body_start = first.start().to_u32();
            let body_end = last.end().to_u32();
            let tokens = self.tokens.get_or_init(|| tokens::Tokens::new(self.source));
            let body = statements
                .into_iter()
                .map(|s| tokens.statement(s, self.source))
                .collect();
            let line = self.line(&f.name);
            let (outer_start, outer_end) = (f.start().to_u32(), f.end().to_u32());
            let span = no_mistakes_rules_testing::test_no_duplicate_bodies::TestSpan {
                outer_start,
                outer_end,
                body_start,
                body_end,
            };
            let mut test = native::statement_body(
                line,
                f.name.start().to_usize() - self.starts()[line - 1] + 1,
                span,
                f.name.to_string(),
                body,
                None,
            );
            if let Some((path, offset)) = suite {
                test.collecting_classes.push((path.to_owned(), offset));
            }
            self.cases.bodies.push(test);
        }
    }
}

#[cfg(test)]
mod tests;

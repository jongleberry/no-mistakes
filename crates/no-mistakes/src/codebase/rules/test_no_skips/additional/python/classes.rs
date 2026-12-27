use super::{calls, imports, BTreeMap, Reader, Stmt};
use ruff_python_ast::StmtClassDef;
use ruff_text_size::Ranged;

impl Reader<'_> {
    pub(super) fn class(
        &mut self,
        class: &StmtClassDef,
        base: Option<&'static str>,
        mut params: bool,
        globals: &BTreeMap<String, String>,
        module: Option<&BTreeMap<String, String>>,
    ) {
        let pytest = class.name.starts_with("Test") && !class.body.iter().any(|stmt| {
            matches!(stmt, Stmt::FunctionDef(f) if matches!(f.name.as_str(), "__init__" | "__new__"))
        });
        if (base == Some("<local>") && !pytest) || imports::excluded(&class.body) {
            return;
        }
        let start = self.cases.checkpoint();
        let asynchronous = base == Some("unittest.IsolatedAsyncioTestCase");
        let saved = self.unittest;
        self.unittest = base != Some("<local>");
        for d in &class.decorator_list {
            params |= self.mark(&d.expression, false);
        }
        let enclosing = self.imports.clone();
        let outer = module.unwrap_or(&enclosing);
        self.imports.clone_from(outer);

        // A mark can come after the methods it parametrizes.
        if let Some((assignment, expr)) = imports::last_mark(&class.body) {
            for stmt in class
                .body
                .iter()
                .take_while(|s| !std::ptr::eq(*s, assignment))
            {
                self.bind_global(stmt);
            }
            params |= self.mark(expr, true);
            self.imports.clone_from(outer);
        }
        for stmt in &class.body {
            match stmt {
                Stmt::FunctionDef(f) if self.unittest && calls::lifecycle(f, asynchronous) => {
                    self.visit_calls(f, globals);
                }
                Stmt::FunctionDef(f) => {
                    self.function(f, params, globals, Some(class.start().to_u32()));
                }
                Stmt::ClassDef(inner) if !self.unittest && inner.name.starts_with("Test") => {
                    let base = self.base(inner.bases());
                    // A nested class body does not close over the outer class namespace.
                    self.class(inner, base, params, globals, Some(outer));
                }
                _ => {}
            }
            self.bind_global(stmt);
        }
        self.imports = enclosing;
        self.unittest = saved;
        if base.is_none() {
            self.cases.uncertain(start, self.line(&class.name), false);
        }
    }
}

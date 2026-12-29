#[derive(Default)]
struct BindingScan {
    globals: BTreeSet<String>,
    nonlocals: BTreeSet<String>,
}

impl BindingScan {
    fn read(tree: &ruff_python_ast::ModModule) -> Self {
        let mut scan = Self::default();
        scan.visit_body(&tree.body);
        scan
    }
}

impl<'a> Visitor<'a> for BindingScan {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Global(global) => {
                self.globals
                    .extend(global.names.iter().map(|name| name.to_string()));
            }
            Stmt::Nonlocal(nonlocal) => {
                self.nonlocals
                    .extend(nonlocal.names.iter().map(|name| name.to_string()));
            }
            _ => {}
        }
        walk_stmt(self, stmt);
    }
}


#[derive(Default)]
struct DeclarationScan {
    globals: BTreeSet<String>,
    nonlocals: BTreeSet<String>,
}

impl DeclarationScan {
    fn read(body: &[Stmt]) -> Self {
        let mut scan = Self::default();
        for stmt in body {
            scan.visit_stmt(stmt);
        }
        scan
    }
}

impl<'a> Visitor<'a> for DeclarationScan {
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
            Stmt::FunctionDef(_) | Stmt::ClassDef(_) => {}
            _ => walk_stmt(self, stmt),
        }
    }
}

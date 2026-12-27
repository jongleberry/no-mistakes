impl<'a> Reads<'_, 'a> {
    fn conditional(&mut self, branch: &'a ruff_python_ast::StmtIf) {
        self.visit_expr(&branch.test);
        let incoming = self.imports.clone();
        self.visit_body(&branch.body);
        let mut common = std::mem::replace(&mut self.imports, incoming);
        for clause in &branch.elif_else_clauses {
            if let Some(test) = &clause.test {
                self.visit_expr(test);
            }
            // Only effects of evaluating the conditions reach a later arm.
            let next = self.imports.clone();
            self.visit_body(&clause.body);
            intersect(&mut common, &self.imports);
            self.imports = next;
        }
        if branch
            .elif_else_clauses
            .last()
            .is_none_or(|c| c.test.is_some())
        {
            intersect(&mut common, &self.imports);
        }
        self.imports = common;
    }
}

// After a join, only an unambiguous binding proves a file read. Absence
// normally means unknown, except for the two implicit Python names.
fn intersect(common: &mut BTreeMap<String, String>, other: &BTreeMap<String, String>) {
    for name in ["open", "__file__"] {
        if common.get(name) != other.get(name) {
            common.insert(name.to_owned(), String::new());
        }
    }
    common.retain(|key, value| {
        matches!(key.as_str(), "open" | "__file__") || other.get(key) == Some(value)
    });
}

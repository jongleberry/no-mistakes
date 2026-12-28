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
            intersect(&mut common, &self.imports, &mut self.clients);
            self.imports = next;
        }
        if branch
            .elif_else_clauses
            .last()
            .is_none_or(|c| c.test.is_some())
        {
            intersect(&mut common, &self.imports, &mut self.clients);
        }
        self.imports = common;
    }
}

// After a join, only an unambiguous binding proves a file read. Absence
// normally means unknown, except for the two implicit Python names.
fn intersect(
    common: &mut BTreeMap<String, String>,
    other: &BTreeMap<String, String>,
    clients: &mut clients::Clients,
) {
    let alternatives = clients.alternatives(common, other);
    for name in ["open", "__file__"] {
        if common.get(name) != other.get(name)
            && !common.get(name).is_some_and(|s| clients::may_be_client(s))
        {
            common.insert(name.to_owned(), String::new());
        }
    }
    // Preserve possible clients from either arm, including a binding
    // introduced only by a later arm. A marker never proves a route.
    for (key, value) in other {
        if clients::may_be_client(value) && common.get(key) != Some(value) {
            common.insert(key.clone(), clients::POSSIBLE_CLIENT.into());
        }
    }
    common.retain(|key, value| {
        if value == clients::POSSIBLE_CLIENT || other.get(key) == Some(value) {
            return true;
        }
        if clients::may_be_client(value) {
            *value = clients::POSSIBLE_CLIENT.into();
            return true;
        }
        matches!(key.as_str(), "open" | "__file__")
    });
    common.extend(alternatives);
}

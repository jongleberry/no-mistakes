use super::bindings::{
    collect_direct_lexical_names, collect_hoisted_vars, for_each_binding_name, for_each_param_name,
};
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, AssignmentTarget, BlockStatement, CatchClause,
    ForInStatement, ForOfStatement, ForStatement, ForStatementInit, ForStatementLeft, Function,
    SimpleAssignmentTarget, Statement, SwitchStatement, UpdateExpression,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;
use std::collections::HashSet;

pub(in super::super) fn collect_unshadowed_writes(stmts: &[Statement<'_>]) -> HashSet<String> {
    let mut scan = WriteScan {
        shadowed: Vec::new(),
        writes: HashSet::new(),
    };
    for stmt in stmts {
        scan.visit_statement(stmt);
    }
    scan.writes
}

struct WriteScan {
    shadowed: Vec<HashSet<String>>,
    writes: HashSet<String>,
}

impl WriteScan {
    fn record(&mut self, name: &str) {
        if !self.shadowed.iter().any(|s| s.contains(name)) {
            self.writes.insert(name.to_owned());
        }
    }

    fn push_names(&mut self, names: Vec<String>) {
        self.shadowed.push(names.into_iter().collect());
    }
}

impl<'a> Visit<'a> for WriteScan {
    fn visit_assignment_expression(&mut self, expr: &AssignmentExpression<'a>) {
        if let AssignmentTarget::AssignmentTargetIdentifier(id) = &expr.left {
            self.record(id.name.as_str());
        }
        walk::walk_assignment_expression(self, expr);
    }

    fn visit_update_expression(&mut self, expr: &UpdateExpression<'a>) {
        if let SimpleAssignmentTarget::AssignmentTargetIdentifier(id) = &expr.argument {
            self.record(id.name.as_str());
        }
        walk::walk_update_expression(self, expr);
    }

    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        let mut names = Vec::new();
        collect_direct_lexical_names(&block.body, &mut names);
        self.push_names(names);
        walk::walk_block_statement(self, block);
        self.shadowed.pop();
    }

    fn visit_function(&mut self, func: &Function<'a>, flags: ScopeFlags) {
        let mut names = Vec::new();
        for_each_param_name(&func.params, &mut |n| names.push(n.to_owned()));
        if let Some(body) = &func.body {
            collect_hoisted_vars(&body.statements, &mut names);
            collect_direct_lexical_names(&body.statements, &mut names);
        }
        self.push_names(names);
        walk::walk_function(self, func, flags);
        self.shadowed.pop();
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        let mut names = Vec::new();
        for_each_param_name(&arrow.params, &mut |n| names.push(n.to_owned()));
        if let Some(stmts) = no_mistakes_ts_facts::ast::arrow_function_body_statements(&arrow.body)
        {
            collect_hoisted_vars(stmts, &mut names);
            collect_direct_lexical_names(stmts, &mut names);
        }
        self.push_names(names);
        walk::walk_arrow_function_expression(self, arrow);
        self.shadowed.pop();
    }

    fn visit_catch_clause(&mut self, clause: &CatchClause<'a>) {
        let mut names = Vec::new();
        if let Some(param) = &clause.param {
            for_each_binding_name(&param.pattern, &mut |n| names.push(n.to_owned()));
        }
        self.push_names(names);
        walk::walk_catch_clause(self, clause);
        self.shadowed.pop();
    }

    fn visit_for_statement(&mut self, stmt: &ForStatement<'a>) {
        let mut names = Vec::new();
        if let Some(ForStatementInit::VariableDeclaration(decl)) = &stmt.init {
            for d in &decl.declarations {
                for_each_binding_name(&d.id, &mut |n| names.push(n.to_owned()));
            }
        }
        self.push_names(names);
        walk::walk_for_statement(self, stmt);
        self.shadowed.pop();
    }

    fn visit_for_in_statement(&mut self, stmt: &ForInStatement<'a>) {
        let mut names = Vec::new();
        if let ForStatementLeft::VariableDeclaration(decl) = &stmt.left {
            for d in &decl.declarations {
                for_each_binding_name(&d.id, &mut |n| names.push(n.to_owned()));
            }
        }
        self.push_names(names);
        walk::walk_for_in_statement(self, stmt);
        self.shadowed.pop();
    }

    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'a>) {
        let mut names = Vec::new();
        if let ForStatementLeft::VariableDeclaration(decl) = &stmt.left {
            for d in &decl.declarations {
                for_each_binding_name(&d.id, &mut |n| names.push(n.to_owned()));
            }
        }
        self.push_names(names);
        walk::walk_for_of_statement(self, stmt);
        self.shadowed.pop();
    }

    fn visit_switch_statement(&mut self, stmt: &SwitchStatement<'a>) {
        let mut names = Vec::new();
        for case in &stmt.cases {
            collect_direct_lexical_names(&case.consequent, &mut names);
        }
        self.push_names(names);
        walk::walk_switch_statement(self, stmt);
        self.shadowed.pop();
    }
}

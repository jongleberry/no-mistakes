use oxc_ast::ast::{
    ArrowFunctionExpression, BindingPattern, Declaration, FormalParameters, Function, Statement,
    StaticBlock, VariableDeclaration, VariableDeclarationKind,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;

pub(super) fn for_each_binding_name(pattern: &BindingPattern<'_>, f: &mut impl FnMut(&str)) {
    match pattern {
        BindingPattern::BindingIdentifier(id) => f(id.name.as_str()),
        BindingPattern::ObjectPattern(obj) => {
            for prop in &obj.properties {
                for_each_binding_name(&prop.value, f);
            }
            if let Some(rest) = &obj.rest {
                for_each_binding_name(&rest.argument, f);
            }
        }
        BindingPattern::ArrayPattern(arr) => {
            for elem in arr.elements.iter().filter_map(|e| e.as_binding_pattern()) {
                for_each_binding_name(elem, f);
            }
            if let Some(rest) = &arr.rest {
                for_each_binding_name(&rest.argument, f);
            }
        }
        BindingPattern::AssignmentPattern(assign) => {
            for_each_binding_name(&assign.left, f);
        }
    }
}

pub(super) fn for_each_param_name(params: &FormalParameters<'_>, f: &mut impl FnMut(&str)) {
    for param in &params.items {
        for_each_binding_name(&param.pattern, f);
    }
    if let Some(rest) = &params.rest {
        for_each_binding_name(&rest.rest.argument, f);
    }
}

pub(in super::super) fn collect_direct_lexical_names(
    stmts: &[Statement<'_>],
    out: &mut Vec<String>,
) {
    for stmt in stmts {
        match stmt {
            Statement::VariableDeclaration(decl) => {
                for d in &decl.declarations {
                    for_each_binding_name(&d.id, &mut |name| out.push(name.to_owned()));
                }
            }
            Statement::FunctionDeclaration(func) => {
                if let Some(id) = &func.id {
                    out.push(id.name.to_string());
                }
            }
            Statement::ClassDeclaration(class) => {
                if let Some(id) = &class.id {
                    out.push(id.name.to_string());
                }
            }
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::VariableDeclaration(decl) => {
                    for d in &decl.declarations {
                        for_each_binding_name(&d.id, &mut |name| out.push(name.to_owned()));
                    }
                }
                Declaration::FunctionDeclaration(func) => {
                    if let Some(id) = &func.id {
                        out.push(id.name.to_string());
                    }
                }
                Declaration::ClassDeclaration(class) => {
                    if let Some(id) = &class.id {
                        out.push(id.name.to_string());
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
}

pub(in super::super) fn collect_hoisted_vars(stmts: &[Statement<'_>], out: &mut Vec<String>) {
    struct VarScan<'a>(&'a mut Vec<String>);
    impl<'a> Visit<'a> for VarScan<'_> {
        fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}
        fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}
        fn visit_static_block(&mut self, _: &StaticBlock<'a>) {}
        fn visit_variable_declaration(&mut self, decl: &VariableDeclaration<'a>) {
            if decl.kind == VariableDeclarationKind::Var {
                for d in &decl.declarations {
                    for_each_binding_name(&d.id, &mut |name| self.0.push(name.to_owned()));
                }
            }
            walk::walk_variable_declaration(self, decl);
        }
    }
    let mut scan = VarScan(out);
    for stmt in stmts {
        scan.visit_statement(stmt);
    }
}

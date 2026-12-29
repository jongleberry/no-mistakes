use super::lexical::{Binding, FragmentBindings, Key, Read};
use super::SqlTagNames;
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, AssignmentTarget, BindingPattern, Expression,
    FormalParameter, Function, Program, ReturnStatement, TSType, TSTypeName, VariableDeclaration,
    VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;
use std::collections::HashSet;

mod functions;
mod iteration;
mod patterns;
mod record;

/// Fragment ownership, including aliases, parameter defaults and helpers.
pub(in crate::embedded::tags) fn collect_fragment_bindings(
    program: &Program<'_>,
    tags: &SqlTagNames,
    sql_statement_types: &HashSet<String>,
) -> FragmentBindings {
    let mut collector = Collector {
        tags,
        sql_statement_types,
        bindings: FragmentBindings {
            offsets: no_mistakes_ts_facts::ast::value_binding_spans(program),
            ..Default::default()
        },
        dependents: FxHashMap::default(),
        helper_names: FxHashMap::default(),
        arrays: FxHashMap::default(),
        return_targets: Vec::new(),
        iterations: Default::default(),
        writes: Vec::new(),
        links: Vec::new(),
        write_source: None,
    };
    collector.bindings.collect_imported(program);
    collector.bindings.module_constants(program, tags);
    collector.visit_program(program);
    collector.bindings.finish_captures();
    collector.note_field_writes();
    // Build alias edges once, then propagate to closure. A pass cutoff
    // silently reads longer fragment alias chains as bind values.
    let mut pending: Vec<_> = collector.bindings.keys.iter().cloned().collect();
    while let Some(key) = pending.pop() {
        for dependent in collector.dependents.get(&key).into_iter().flatten() {
            if collector.bindings.keys.insert(dependent.clone()) {
                pending.push(dependent.clone());
            }
        }
    }
    collector
        .bindings
        .invalidate(collector.writes, &mut collector.links);
    collector.bindings.sources = Default::default();
    collector.bindings.index_evidence(collector.links);
    collector.bindings
}

struct Collector<'t, 'a> {
    arrays: FxHashMap<u32, &'a oxc_ast::ast::ArrayExpression<'a>>,
    tags: &'t SqlTagNames,
    sql_statement_types: &'t HashSet<String>,
    bindings: FragmentBindings,
    dependents: FxHashMap<Key, Vec<Key>>,
    helper_names: FxHashMap<u32, Binding>,
    return_targets: Vec<Option<Key>>,
    iterations: crate::fx::FxHashSet<Key>,
    writes: Vec<(Key, Option<String>, Option<Binding>)>,
    write_source: Option<Binding>,
    links: Vec<(Binding, Binding)>,
}

impl<'a> Visit<'a> for Collector<'_, 'a> {
    fn enter_node(&mut self, kind: oxc_ast::AstKind<'a>) {
        self.bindings
            .enter(kind, &self.helper_names, &mut self.arrays);
    }
    fn leave_node(&mut self, kind: oxc_ast::AstKind<'a>) {
        self.bindings.calls.leave(kind);
    }
    fn visit_for_of_statement(&mut self, stmt: &oxc_ast::ast::ForOfStatement<'a>) {
        self.iteration(stmt);
        walk::walk_for_of_statement(self, stmt);
    }

    fn visit_formal_parameters(&mut self, params: &oxc_ast::ast::FormalParameters<'a>) {
        self.record_parameters(params);
        walk::walk_formal_parameters(self, params);
    }

    fn visit_call_expression(&mut self, call: &oxc_ast::ast::CallExpression<'a>) {
        self.bindings.append_operand(call, self.tags);
        walk::walk_call_expression(self, call);
    }
    fn visit_formal_parameter(&mut self, parameter: &FormalParameter<'a>) {
        if let (BindingPattern::BindingIdentifier(ident), Some(annotation)) =
            (&parameter.pattern, &parameter.type_annotation)
        {
            if let TSType::TSTypeReference(reference) = &annotation.type_annotation {
                if matches!(&reference.type_name, TSTypeName::IdentifierReference(name)
                    if self.sql_statement_types.contains(name.name.as_str()))
                {
                    // Seed the existing return/alias closure during this same
                    // walk. Imported type aliases carry the verified builder
                    // contract; an unrecognized type spelling does not.
                    self.bindings
                        .keys
                        .insert((false, self.bindings.declaration(ident.span.start)));
                }
            }
        }
        if let Some(init) = &parameter.initializer {
            if let BindingPattern::BindingIdentifier(id) = &parameter.pattern {
                self.bindings.defaults.insert(
                    self.bindings.declaration(id.span.start),
                    super::Source::of(init),
                );
            }
            self.initialize(&parameter.pattern, init);
        }
        walk::walk_formal_parameter(self, parameter);
    }

    fn visit_variable_declaration(&mut self, declaration: &VariableDeclaration<'a>) {
        self.bindings.collect_plain(declaration);
        walk::walk_variable_declaration(self, declaration);
    }

    fn visit_variable_declarator(&mut self, declarator: &VariableDeclarator<'a>) {
        if let Some(init) = &declarator.init {
            self.initialize(&declarator.id, init);
        }
        walk::walk_variable_declarator(self, declarator);
    }

    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        if let Some(source) = self.assignment_source(assignment) {
            let previous = self.write_source.replace(source);
            self.visit_assignment_target(&assignment.left);
            self.write_source = previous;
        }
        self.visit_expression(&assignment.right);
    }

    // Destructuring and loop targets have no single initializer to record.
    fn visit_assignment_target(&mut self, target: &AssignmentTarget<'a>) {
        self.record_write(target);
        walk::walk_assignment_target(self, target);
    }

    fn visit_assignment_target_property_identifier(
        &mut self,
        property: &oxc_ast::ast::AssignmentTargetPropertyIdentifier<'a>,
    ) {
        self.assigned(&property.binding);
        walk::walk_assignment_target_property_identifier(self, property);
    }

    fn visit_binding_pattern(&mut self, pattern: &BindingPattern<'a>) {
        if let BindingPattern::AssignmentPattern(default) = pattern {
            self.initialize(&default.left, &default.right);
        }
        walk::walk_binding_pattern(self, pattern);
    }

    fn visit_function(&mut self, function: &Function<'a>, flags: ScopeFlags) {
        self.bindings.note_helper(function);
        let target = self.function_key(function);
        self.return_targets.push(target);
        walk::walk_function(self, function, flags);
        self.return_targets.pop();
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        let name = self.helper_names.get(&arrow.span.start);
        let key = name.filter(|_| !arrow.r#async).map(|id| (true, id.clone()));
        if let (Some(key), Some(expression)) = (&key, arrow.body.as_expression()) {
            self.record(key.clone(), expression);
        }
        self.return_targets.push(key);
        walk::walk_arrow_function_expression(self, arrow);
        self.return_targets.pop();
    }

    fn visit_return_statement(&mut self, statement: &ReturnStatement<'a>) {
        if let (Some(Some(key)), Some(argument)) = (self.return_targets.last(), &statement.argument)
        {
            self.record(key.clone(), argument);
        }
        walk::walk_return_statement(self, statement);
    }
}

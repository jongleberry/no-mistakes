use super::lexical::{Binding, FragmentBindings, Key, Read};
use super::{yields_fragment, SqlTagNames};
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
mod patterns;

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
        helper_names: crate::fx::FxHashMap::default(),
        return_targets: Vec::new(),
        writes: Vec::new(),
    };
    collector.bindings.collect_imported(program);
    collector.visit_program(program);
    collector.bindings.invalidate(collector.writes);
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
    collector.bindings
}

struct Collector<'t> {
    tags: &'t SqlTagNames,
    sql_statement_types: &'t HashSet<String>,
    bindings: FragmentBindings,
    dependents: FxHashMap<Key, Vec<Key>>,
    helper_names: FxHashMap<u32, Binding>,
    return_targets: Vec<Option<Key>>,
    writes: Vec<(Key, Option<String>)>,
}

impl Collector<'_> {
    fn record(&mut self, key: Key, init: &Expression<'_>) {
        if let Expression::ObjectExpression(object) = unwrap_ts_wrappers(init) {
            return self.record_properties(&key, object, false);
        }
        self.record_sources(&key, init);
        let mut dependencies = Vec::new();
        // Shadowing is intentionally unknown in this file-wide projection.
        let direct = yields_fragment(init, &mut |_| false, self.tags, &mut |read| {
            dependencies.push(self.bindings.key(read));
            false
        });
        if direct {
            self.bindings.keys.insert(key);
        } else {
            for dependency in dependencies {
                self.dependents
                    .entry(dependency)
                    .or_default()
                    .push(key.clone());
            }
        }
    }
}

impl<'a> Visit<'a> for Collector<'_> {
    fn visit_formal_parameters(&mut self, params: &oxc_ast::ast::FormalParameters<'a>) {
        self.record_parameters(params);
        walk::walk_formal_parameters(self, params);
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
        if let AssignmentTarget::AssignmentTargetIdentifier(ident) = &assignment.left {
            self.binding(
                self.bindings.binding(ident.name.as_str(), ident.span.start),
                &assignment.right,
            );
            self.visit_expression(&assignment.right);
        } else {
            walk::walk_assignment_expression(self, assignment);
        }
    }

    // Destructuring and loop targets have no single initializer to record.
    fn visit_assignment_target(&mut self, target: &AssignmentTarget<'a>) {
        if let AssignmentTarget::AssignmentTargetIdentifier(id) = target {
            self.assigned(id);
        } else if let Some(member) = target.as_member_expression() {
            if let Some(read) = Read::of(member.object()) {
                let name = member.static_property_name().and_then(|name| name.as_str());
                self.writes
                    .push((self.bindings.key(&read), name.map(str::to_owned)));
            }
        }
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
        let target = self.function_key(function);
        self.return_targets.push(target);
        walk::walk_function(self, function, flags);
        self.return_targets.pop();
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        let key = self
            .helper_names
            .get(&arrow.span.start)
            .cloned()
            .filter(|_| !arrow.r#async)
            .map(|name| (true, name));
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

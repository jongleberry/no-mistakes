use crate::erased_visit_fn::visit_expressions;
use crate::idents::ident_key;
use crate::schema_state::replay::alter;
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SchemaFunctionKey, SchemaProvenance, SchemaRelation, SchemaState,
};
use sqlparser::ast::Expr;
use std::collections::BTreeSet;
use std::ops::ControlFlow;

type RelationKey = (String, String);

#[derive(Default)]
struct Dependencies {
    indexes: Vec<(RelationKey, String)>,
    columns: Vec<(RelationKey, String)>,
}

pub(super) fn drop(state: &mut SchemaState, function: &SchemaFunctionKey, at: &SchemaProvenance) {
    let overloaded = state
        .functions
        .keys()
        .any(|candidate| candidate.schema == function.schema && candidate.name == function.name);
    let mut dependencies = Dependencies::default();
    for (key, relation) in &mut state.relations {
        let mut inspect = Inspection {
            function,
            overloaded,
            unknown: BTreeSet::new(),
        };
        inspect.drop_local(key, relation, &mut dependencies);
        for category in inspect.unknown {
            relation.coverage.mark_unknown(
                category,
                "expression may reference a dropped function",
                at,
            );
        }
    }
    for (table, name) in dependencies.indexes {
        alter::drop_partition_indexes(state, &table, &name);
    }
    for (table, column) in dependencies.columns {
        alter::drop_column_cascade(state, &table, &column, at);
    }
}

struct Inspection<'a> {
    function: &'a SchemaFunctionKey,
    overloaded: bool,
    unknown: BTreeSet<Cat>,
}

impl Inspection<'_> {
    fn drop_local(
        &mut self,
        key: &RelationKey,
        relation: &mut SchemaRelation,
        deps: &mut Dependencies,
    ) {
        relation.triggers.retain(|_, trigger| {
            &trigger.function != self.function
                && !self.depends_on(trigger.ast.condition.iter(), Cat::Triggers)
        });
        relation.policies.retain(|_, policy| {
            !self.depends_on(
                policy
                    .using_ast
                    .iter()
                    .chain(&policy.check_ast)
                    .map(Box::as_ref),
                Cat::Rls,
            )
        });
        relation.check_constraints.retain(|_, check| {
            !self.depends_on(check.expression.iter().map(Box::as_ref), Cat::Constraints)
        });
        relation.indexes.retain(|name, index| {
            let dependent = index.ast.as_ref().is_some_and(|ast| {
                self.depends_on(
                    ast.predicate
                        .iter()
                        .chain(ast.columns.iter().map(|key| &key.column.expr)),
                    Cat::Indexes,
                )
            });
            if dependent {
                deps.indexes.push((key.clone(), name.clone()));
            }
            !dependent
        });
        for column in &mut relation.columns {
            if self.depends_on(column.default_ast.iter().map(Box::as_ref), Cat::Columns) {
                column.default_ast = None;
                column.default_expression = None;
            }
            if self.depends_on(column.generated_ast.iter().map(Box::as_ref), Cat::Columns) {
                deps.columns.push((key.clone(), column.name.clone()));
            }
        }
    }

    fn depends_on<'a>(&mut self, exprs: impl IntoIterator<Item = &'a Expr>, category: Cat) -> bool {
        exprs.into_iter().any(|expr| {
            visit_expressions(expr, |node| {
                let Expr::Function(call) = node else {
                    return ControlFlow::Continue(());
                };
                let mut name = call
                    .name
                    .0
                    .iter()
                    .rev()
                    .filter_map(|part| part.as_ident())
                    .map(ident_key);
                if name.next().as_deref() != Some(&self.function.name) {
                    return ControlFlow::Continue(());
                }
                match name.next() {
                    Some(schema) if schema != self.function.schema => (),
                    Some(_) if !self.overloaded => return ControlFlow::Break(()),
                    _ => {
                        self.unknown.insert(category);
                    }
                }
                ControlFlow::Continue(())
            })
            .is_break()
        })
    }
}

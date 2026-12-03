use crate::erased_visit_fn::visit_expressions;
use crate::schema_state::replay::alter;
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SchemaFunctionKey, SchemaProvenance, SchemaRelation, SchemaState,
};
use sqlparser::ast::Expr;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::ControlFlow;

type RelationKey = (String, String);
mod arguments;
use arguments::Reference;

#[derive(Default)]
struct Dependencies {
    tables: Vec<RelationKey>,
    indexes: Vec<(RelationKey, String)>,
    columns: Vec<(RelationKey, String)>,
}

#[derive(Clone, Copy)]
enum DroppedObject<'a> {
    Function {
        key: &'a SchemaFunctionKey,
        overloaded: bool,
        proven: bool,
    },
    Enum(&'a RelationKey),
}

pub(super) fn drop_function(
    state: &mut SchemaState,
    key: &SchemaFunctionKey,
    proven: bool,
    at: &SchemaProvenance,
) {
    let overloaded = state
        .functions
        .keys()
        .any(|candidate| candidate.schema == key.schema && candidate.name == key.name);
    drop_expressions(
        state,
        DroppedObject::Function {
            key,
            overloaded,
            proven,
        },
        at,
    );
}

pub(super) fn drop_enum(state: &mut SchemaState, key: &RelationKey, at: &SchemaProvenance) {
    drop_expressions(state, DroppedObject::Enum(key), at);
}

fn drop_expressions(state: &mut SchemaState, object: DroppedObject<'_>, at: &SchemaProvenance) {
    let reason = match object {
        DroppedObject::Function { .. } => "expression may reference a dropped function",
        DroppedObject::Enum(_) => "expression may reference a dropped type",
    };
    let mut dependencies = Dependencies::default();
    for (key, relation) in &mut state.relations {
        let mut inspect = Inspection {
            object,
            unknown: BTreeSet::new(),
            columns: relation
                .columns
                .iter()
                .filter(|_| relation.coverage.columns.is_proven())
                .map(|col| (col.name.clone(), col.data_type.clone()))
                .collect(),
        };
        inspect.drop_local(key, relation, &mut dependencies);
        for category in inspect.unknown {
            relation.coverage.mark_unknown(category, reason, at);
            if category == Cat::Partitions {
                for affected in Cat::ALL {
                    relation.coverage.mark_unknown(affected, reason, at);
                }
            }
        }
    }
    for (table, name) in dependencies.indexes {
        alter::drop_partition_indexes(state, &table, &name);
    }
    for (table, column) in dependencies.columns {
        alter::drop_column_cascade(state, &table, &column, at);
    }
    for key in dependencies.tables {
        if state.relations.contains_key(&key) {
            let target = crate::schema_state::SqlQualifiedName {
                schema: Some(key.0),
                name: key.1,
            };
            super::super::super::apply_table::drop_table(state, &target, true, true, at);
        }
    }
}

struct Inspection<'a> {
    object: DroppedObject<'a>,
    unknown: BTreeSet<Cat>,
    columns: BTreeMap<String, String>,
}

impl Inspection<'_> {
    fn drop_local(
        &mut self,
        key: &RelationKey,
        relation: &mut SchemaRelation,
        deps: &mut Dependencies,
    ) {
        if self.depends_on(
            relation.partition_key_ast.iter().map(Box::as_ref),
            Cat::Partitions,
        ) {
            deps.tables.push(key.clone());
            return;
        }
        relation.triggers.retain(|_, trigger| {
            if let DroppedObject::Function { key, proven, .. } = self.object {
                if key == &trigger.function {
                    if proven {
                        return false;
                    }
                    self.unknown.insert(Cat::Triggers);
                }
            }
            !self.depends_on(trigger.ast.condition.iter(), Cat::Triggers)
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
                match self.object.reference(node, &self.columns) {
                    Some(Reference::Bound) => return ControlFlow::Break(()),
                    Some(Reference::Unresolved) => {
                        self.unknown.insert(category);
                    }
                    None => {}
                }
                ControlFlow::Continue(())
            })
            .is_break()
        })
    }
}

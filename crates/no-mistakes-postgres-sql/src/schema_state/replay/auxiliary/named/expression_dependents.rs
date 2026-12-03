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

#[derive(Clone, Copy)]
enum DroppedObject<'a> {
    Function {
        key: &'a SchemaFunctionKey,
        overloaded: bool,
    },
    Enum(&'a RelationKey),
}

pub(super) fn drop_function(
    state: &mut SchemaState,
    key: &SchemaFunctionKey,
    at: &SchemaProvenance,
) {
    let overloaded = state
        .functions
        .keys()
        .any(|candidate| candidate.schema == key.schema && candidate.name == key.name);
    drop_expressions(state, DroppedObject::Function { key, overloaded }, at);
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
        };
        inspect.drop_local(key, relation, &mut dependencies);
        for category in inspect.unknown {
            relation.coverage.mark_unknown(category, reason, at);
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
    object: DroppedObject<'a>,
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
            !matches!(self.object, DroppedObject::Function { key, .. } if key == &trigger.function)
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
                match self.object.reference(node) {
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

enum Reference {
    Bound,
    Unresolved,
}

impl DroppedObject<'_> {
    fn reference(&self, expression: &Expr) -> Option<Reference> {
        match self {
            Self::Enum((schema, name)) => {
                let cast = super::super::type_references::cast_type(expression)?;
                reference_to(&cast.name, cast.schema.as_deref(), name, schema, false)
            }
            Self::Function { key, overloaded } => {
                let Expr::Function(call) = expression else {
                    return None;
                };
                let mut name = call
                    .name
                    .0
                    .iter()
                    .rev()
                    .filter_map(|part| part.as_ident())
                    .map(ident_key);
                reference_to(
                    &name.next()?,
                    name.next().as_deref(),
                    &key.name,
                    &key.schema,
                    *overloaded,
                )
            }
        }
    }
}

fn reference_to(
    name: &str,
    schema: Option<&str>,
    dropped_name: &str,
    dropped_schema: &str,
    overloaded: bool,
) -> Option<Reference> {
    if name != dropped_name {
        return None;
    }
    match schema {
        Some(schema) if schema != dropped_schema => None,
        Some(_) if !overloaded => Some(Reference::Bound),
        _ => Some(Reference::Unresolved),
    }
}
